//! Cloud-storage sources and destinations for file transfer.
//!
//! Resolves a [`FileStore`](crate::transport::FileStore) to a local staging
//! file (download from cloud) or pushes a staged local file up to a cloud
//! store (upload to cloud). Uses plain HTTP(S) with any auth supplied in the
//! object URL (SAS token, presigned S3 URL, or public/object-level access), so
//! no cloud SDK is required on the control node.

use crate::transport::{FileStore, TransportError, TransportResult};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncWriteExt as _;

const USER_AGENT: &str = "remotex/0.1.0";

/// Build the control-node-side staging directory: `<tmp>/.remotex-staging`,
/// creating it (and any parents) if missing.
pub fn staging_dir(override_dir: Option<&Path>) -> TransportResult<PathBuf> {
    let dir = override_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::temp_dir().join(".remotex-staging"));
    std::fs::create_dir_all(&dir)
        .map_err(|e| TransportError::Io(std::io::Error::other(e.to_string())))?;
    Ok(dir)
}

/// A sanitized file name for a staged object, unique per transfer.
fn stage_name(store: &FileStore) -> String {
    match store {
        FileStore::Local { path } => path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("remotex-file")
            .to_string(),
        FileStore::AzureBlob { blob, .. } => blob.rsplit('/').next().unwrap_or("blob").to_string(),
        FileStore::AzureFileShare { path, .. } => path.rsplit('/').next().unwrap_or("file").to_string(),
        FileStore::Awss3 { key, .. } => key.rsplit('/').next().unwrap_or("object").to_string(),
    }
}

/// Resolve a `FileStore` to a local path ready to be sent to the remote host:
/// - `Local` → returned as-is (must already exist)
/// - cloud stores → downloaded via HTTP(S) into the staging directory
pub async fn resolve_source(store: &FileStore, staging_dir: &Path) -> TransportResult<PathBuf> {
    match store {
        FileStore::Local { path } => {
            if path.is_file() {
                Ok(path.clone())
            } else {
                Err(TransportError::Other(format!(
                    "local source file not found: {}",
                    path.display()
                )))
            }
        }
        FileStore::AzureBlob { container, blob, sas_token, account_name } => {
            let url = azure_blob_url(account_name, container, blob, sas_token);
            let name = stage_name(store);
            download_to_staging(&url, &name, staging_dir).await
        }
        FileStore::AzureFileShare { share, path, sas_token, account_name } => {
            let url = azure_file_share_url(account_name, share, path, sas_token);
            let name = stage_name(store);
            download_to_staging(&url, &name, staging_dir).await
        }
        FileStore::Awss3 { bucket, key, region, presigned_url } => {
            let url = presigned_url
                .clone()
                .unwrap_or_else(|| aws_s3_url(bucket, key, region));
            let name = stage_name(store);
            download_to_staging(&url, &name, staging_dir).await
        }
    }
}

/// Push a staged local file up to a cloud destination:
/// - `Local` → nothing to do (fetch destinations that are local are handled by
///   the transport writing straight to `destination`)
/// - cloud stores → PUT the file contents to the object URL
pub async fn upload_to_destination(file: &Path, store: &FileStore) -> TransportResult<()> {
    match store {
        FileStore::Local { .. } => Ok(()),
        FileStore::AzureBlob { container, blob, sas_token, account_name } => {
            let url = azure_blob_url(account_name, container, blob, sas_token);
            put_file_to_url(&url, file).await
        }
        FileStore::AzureFileShare { share, path, sas_token, account_name } => {
            let url = azure_file_share_url(account_name, share, path, sas_token);
            put_azure_file_share(&url, file, sas_token).await
        }
        FileStore::Awss3 { presigned_url, .. } => {
            let url = presigned_url
                .clone()
                .ok_or_else(|| {
                    TransportError::Other("S3 destination requires a presigned_url".into())
                })?;
            put_file_to_url(&url, file).await
        }
    }
}

/// Download one object from `url` into `<staging_dir>/<name>`.
async fn download_to_staging(url: &str, name: &str, staging_dir: &Path) -> TransportResult<PathBuf> {
    let client = reqwest::ClientBuilder::new()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|e| TransportError::Other(format!("build http client: {e}")))?;

    let out_path = staging_dir.join(name);
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| TransportError::Other(format!("download {url}: {e}")))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(TransportError::Other(format!(
            "download {url}: HTTP {} {}",
            status,
            body
        )));
    }

    let mut file = tokio::fs::File::create(&out_path)
        .await
        .map_err(|e| TransportError::Io(std::io::Error::other(e.to_string())))?;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| TransportError::Other(format!("download {url}: {e}")))?
    {
        file.write_all(&chunk)
            .await
            .map_err(|e| TransportError::Io(std::io::Error::other(e.to_string())))?;
    }
    file.flush()
        .await
        .map_err(|e| TransportError::Io(std::io::Error::other(e.to_string())))?;
    Ok(out_path)
}

/// PUT `file` contents to `url` (Azure Blob or a presigned S3 URL).
async fn put_file_to_url(url: &str, file: &Path) -> TransportResult<()> {
    let client = reqwest::ClientBuilder::new()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| TransportError::Other(format!("build http client: {e}")))?;

    let bytes = tokio::fs::read(file)
        .await
        .map_err(|e| TransportError::Io(std::io::Error::other(e.to_string())))?;

    let response = client
        .put(url)
        .header(reqwest::header::CONTENT_LENGTH, bytes.len())
        .body(bytes)
        .send()
        .await
        .map_err(|e| TransportError::Other(format!("upload {url}: {e}")))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(TransportError::Other(format!(
            "upload {url}: HTTP {} {}",
            status,
            body
        )));
    }
    Ok(())
}

/// Azure File Share upload: create the file (zero-length) then write its one
/// byte range, since File Share cannot be replaced with a single PUT.
async fn put_azure_file_share(url: &str, file: &Path, sas_token: &Option<String>) -> TransportResult<()> {
    let client = reqwest::ClientBuilder::new()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| TransportError::Other(format!("build http client: {e}")))?;
    let bytes = tokio::fs::read(file)
        .await
        .map_err(|e| TransportError::Io(std::io::Error::other(e.to_string())))?;
    let len = bytes.len();

    let url_with_comp = if url.contains('?') {
        format!("{url}&comp=range")
    } else {
        match sas_token.as_deref() {
            Some(token) if !token.is_empty() => format!("{url}?{token}&comp=range"),
            _ => format!("{url}?comp=range"),
        }
    };

    // 1. Create the empty file.
    let create_resp = client
        .put(url)
        .header("x-ms-type", "file")
        .header("x-ms-content-length", len.to_string())
        .header("x-ms-version", "2023-08-03")
        .send()
        .await
        .map_err(|e| TransportError::Other(format!("create azure file share {url}: {e}")))?;
    let create_status = create_resp.status();
    if !create_status.is_success() {
        let body = create_resp.text().await.unwrap_or_default();
        return Err(TransportError::Other(format!(
            "create azure file share {url}: HTTP {} {}",
            create_status,
            body
        )));
    }

    // 2. Write the single byte range.
    let put_resp = client
        .put(&url_with_comp)
        .header("x-ms-write", "range")
        .header("x-ms-range", format!("bytes=0-{}", len.saturating_sub(1)))
        .header("x-ms-version", "2023-08-03")
        .header(reqwest::header::CONTENT_LENGTH, len)
        .body(bytes)
        .send()
        .await
        .map_err(|e| TransportError::Other(format!("write azure file share {url}: {e}")))?;
    let put_status = put_resp.status();
    if !put_status.is_success() {
        let body = put_resp.text().await.unwrap_or_default();
        return Err(TransportError::Other(format!(
            "write azure file share {url}: HTTP {} {}",
            put_status,
            body
        )));
    }
    Ok(())
}

fn azure_blob_url(
    account_name: &Option<String>,
    container: &str,
    blob: &str,
    sas_token: &Option<String>,
) -> String {
    let account = account_name.as_deref().unwrap_or("");
    let base = if account.is_empty() {
        format!("https://blob.core.windows.net/{container}/{blob}")
    } else {
        format!("https://{account}.blob.core.windows.net/{container}/{blob}")
    };
    append_query(&base, sas_token)
}

fn azure_file_share_url(
    account_name: &Option<String>,
    share: &str,
    path: &str,
    sas_token: &Option<String>,
) -> String {
    let account = account_name.as_deref().unwrap_or("");
    let base = if account.is_empty() {
        format!("https://file.core.windows.net/{share}/{path}")
    } else {
        format!("https://{account}.file.core.windows.net/{share}/{path}")
    };
    append_query(&base, sas_token)
}

fn aws_s3_url(bucket: &str, key: &str, region: &Option<String>) -> String {
    match region {
        Some(r) if !r.is_empty() => format!("https://{bucket}.s3.{r}.amazonaws.com/{key}"),
        _ => format!("https://{bucket}.s3.amazonaws.com/{key}"),
    }
}

fn append_query(base: &str, sas_token: &Option<String>) -> String {
    match sas_token {
        Some(token) if !token.is_empty() => {
            let token = token.trim_start_matches('?');
            format!("{base}?{token}")
        }
        _ => base.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_name_derives_from_object_name() {
        let local = FileStore::Local {
            path: PathBuf::from("/tmp/reports/summary.txt"),
        };
        assert_eq!(stage_name(&local), "summary.txt");

        let blob = FileStore::AzureBlob {
            container: "c".into(),
            blob: "folders/nested/blob.bin".into(),
            sas_token: None,
            account_name: None,
        };
        assert_eq!(stage_name(&blob), "blob.bin");

        let s3 = FileStore::Awss3 {
            bucket: "b".into(),
            key: "logs/2024/app.log".into(),
            region: None,
            presigned_url: None,
        };
        assert_eq!(stage_name(&s3), "app.log");
    }

    #[test]
    fn azure_blob_url_includes_sas() {
        let url = azure_blob_url(
            &Some("acct".into()),
            "container",
            "blob.txt",
            &Some("?sv=2023&sig=abc".into()),
        );
        assert_eq!(
            url,
            "https://acct.blob.core.windows.net/container/blob.txt?sv=2023&sig=abc"
        );
    }

    #[test]
    fn azure_blob_url_without_account() {
        let url = azure_blob_url(&None, "container", "blob.txt", &None);
        assert_eq!(url, "https://blob.core.windows.net/container/blob.txt");
    }

    #[test]
    fn azure_file_share_url_includes_sas() {
        let url = azure_file_share_url(
            &Some("acct".into()),
            "share",
            "dir/file.txt",
            &Some("sig=xyz".into()),
        );
        assert_eq!(url, "https://acct.file.core.windows.net/share/dir/file.txt?sig=xyz");
    }

    #[test]
    fn aws_s3_url_defaults_region() {
        let url = aws_s3_url("bucket", "key.txt", &None);
        assert_eq!(url, "https://bucket.s3.amazonaws.com/key.txt");

        let url = aws_s3_url("bucket", "key.txt", &Some("eu-west-1".into()));
        assert_eq!(url, "https://bucket.s3.eu-west-1.amazonaws.com/key.txt");
    }
}
