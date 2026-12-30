# Cloud Storage

remotex can read files **from** and write files **to** cloud storage, so you can transfer objects between cloud stores and remote hosts without downloading them to the control node first. Cloud URIs are supported as `--source` on `file put` and `--destination` on `file fetch`.

## Supported URI schemes

| Scheme | Description | Example |
|---|---|---|
| `azblob://` | Azure Blob Storage | `azblob://acct/container/blob?sig=...` |
| `azfiles://` | Azure File Share | `azfiles://acct/share/path?sig=...` |
| `s3://` | AWS S3 | `s3://bucket/key?region=us-east-1` |
| `https://` | Presigned / public HTTPS URL | `https://bucket.s3.amazonaws.com/key?sig=...` |

Authentication is supplied inline in the URL (SAS token, presigned URL, or object-level access) — no cloud SDK is required on the control node.

## How cloud transfer works

### `file put` (cloud → remote host)

1. remotex downloads the cloud object into a local staging directory (`.remotex-staging` in the OS temp dir, or `--staging-dir`).
2. It uploads the staged file to the remote host via SSH/`scp` or WinRM.
3. The staged copy is removed.

### `file fetch` (remote host → cloud)

1. remotex downloads the remote file to a local staging file.
2. If the destination is a cloud store, it uploads the staged file to the destination URL.
3. The staged copy is removed.

## URI formats

### Azure Blob Storage

```
azblob://<account>/<container>/<blob>[?<sas_token>]
```

- `account` builds `https://<account>.blob.core.windows.net/<container>/<blob>`
- If `account` is omitted, uses `https://blob.core.windows.net/<container>/<blob>`
- Append a SAS token as the query string (e.g. `?sv=2023&sig=abc`)

**Example**

```bash
remotex file put --host win01 --user Administrator --transport winrm \
  --password '...' \
  --source azblob://myaccount/mycontainer/report.txt?sig=... \
  --remote-path C:\temp\report.txt
```

### Azure File Share

```
azfiles://<account>/<share>/<path>[?<sas_token>]
```

- URL: `https://<account>.file.core.windows.net/<share>/<path>`
- Upload uses the Azure File Share REST API (create zero-length file, then write one byte range).

### AWS S3

```
s3://<bucket>/<key>[?region=<r>][&presigned=<url>]
```

- Without `presigned`: builds `https://<bucket>.s3.<region>.amazonaws.com/<key>` (works for public buckets or when the environment carries AWS credentials understood by the HTTP client).
- With `presigned=<url>`: uses the presigned URL as-is for GET (download) or PUT (upload).

**Example**

```bash
remotex file fetch --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --remote-path /tmp/out.log \
  --destination s3://mybucket/remotex/out.log?region=us-east-1
```

### Presigned HTTPS URL

```
https://<url>
```

A raw presigned or public object URL with auth embedded in the query string. Used as-is for GET or PUT.

## Local files

A plain path (no scheme) is treated as a local file on the control node:

```bash
remotex file put --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --source ./report.txt --remote-path /tmp/report.txt
```

## Staging directory

Cloud objects are staged to `<tmp>/.remotex-staging` by default. Override with the `staging_dir` field on `ConnectionConfig` (library use) or by setting the environment appropriately.

## Next steps

- [CLI Reference](cli-reference.md) — --source and --destination flags
- [Transports](transports.md) — how files move to remote hosts
- [Library Reference](library.md) — `FileStore` and `cloud` module APIs
