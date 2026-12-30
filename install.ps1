#===============================================================================
# remotex - Installer / Upgrader / Uninstaller (PowerShell)
#
# Installs remotex from GitHub Releases on Windows.
#
# Usage:
#   irm https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.ps1 | iex
#   irm ... | iex -- -Version v0.1.0
#   irm ... | iex -- -Upgrade
#   irm ... | iex -- -Uninstall
#===============================================================================

[CmdletBinding()]
param(
    [Parameter()]
    [string]$Version,

    [Parameter()]
    [switch]$Upgrade,

    [Parameter()]
    [switch]$Uninstall,

    [Parameter()]
    [string]$InstallDir = "$env:ProgramFiles\remotex"
)

$REMOTEX_REPO = "Rajkumar-21/remotex"
$REMOTEX_BIN = "remotex.exe"

function Write-Info {
    param([string]$Message)
    Write-Host "[remotex] $Message" -ForegroundColor Cyan
}

function Write-WarningMsg {
    param([string]$Message)
    Write-Host "[remotex] WARNING: $Message" -ForegroundColor Yellow
}

function Write-ErrorMsg {
    param([string]$Message)
    Write-Host "[remotex] ERROR: $Message" -ForegroundColor Red
}

# Detect architecture
$arch = if (([Environment]::Is64BitProcess) -or ([Environment]::Is64BitOperatingSystem)) {
    "x86_64"
} else {
    Write-ErrorMsg "Only 64-bit Windows is supported."
    exit 1
}

# Map to the GitHub release asset name built by .github/workflows/release.yml
$assetName = "remotex-${arch}-pc-windows-msvc.exe"

function Get-LatestTag {
    $url = "https://api.github.com/repos/${REMOTEX_REPO}/releases/latest"
    try {
        $response = Invoke-RestMethod -Uri $url -Method Get -TimeoutSec 30
        return $response.tag_name
    } catch {
        Write-ErrorMsg "Could not fetch latest release from GitHub: $($_.Exception.Message)"
        return $null
    }
}

function Get-DownloadUrl {
    param([string]$VersionTag, [string]$Asset)
    return "https://github.com/${REMOTEX_REPO}/releases/download/${VersionTag}/${Asset}"
}

function Test-RemotexInstalled {
    return (Get-Command $REMOTEX_BIN -ErrorAction SilentlyContinue) -ne $null
}

function Get-InstalledVersion {
    if (Test-RemotexInstalled) {
        try {
            $output = & (Get-Command $REMOTEX_BIN) --version 2>$null
            if ($output -match '(\d+\.\d+\.\d+)') { return $Matches[1] }
        } catch {}
    }
    return "not installed"
}

function Ensure-NormalizedVersion {
    param([string]$Version)
    if (-not $Version) { return $null }
    if ($Version -notmatch '^v') { return "v$Version" }
    return $Version
}

function Uninstall-Remotex {
    Write-Info "Uninstalling remotex..."
    if (-not (Test-RemotexInstalled)) {
        Write-WarningMsg "remotex is not installed."
        return
    }

    $cmd = Get-Command $REMOTEX_BIN -ErrorAction SilentlyContinue
    $binPath = if ($cmd) { $cmd.Source } else { "" }

    # Candidate install locations
    $candidates = @(
        Join-Path $InstallDir $REMOTEX_BIN,
        Join-Path "$env:ProgramFiles\remotex" $REMOTEX_BIN,
        $binPath
    )

    $removed = $false
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path $candidate)) {
            try {
                Remove-Item $candidate -Force -ErrorAction Stop
                Write-Info "Removed $candidate"
                $removed = $true
            } catch {
                Write-WarningMsg "Could not remove $candidate: $($_.Exception.Message)"
            }
        }
    }

    if (-not $removed) {
        Write-ErrorMsg "Could not remove remotex binary. Run as Administrator."
        exit 1
    }

    # Optionally remove install dir if empty
    if ((Test-Path $InstallDir) -and (Get-ChildItem $InstallDir).Count -eq 0) {
        Remove-Item $InstallDir -Force -ErrorAction SilentlyContinue
    }

    Write-Info "remotex uninstalled successfully."
}

function Install-Remotex {
    param([string]$Version)

    # Resolve version
    $versionTag = $Version
    if (-not $versionTag) {
        Write-Info "Fetching latest remotex release..."
        $versionTag = Get-LatestTag
        if (-not $versionTag) { exit 1 }
        Write-Info "Latest version: $versionTag"
    }
    $versionTag = Ensure-NormalizedVersion $versionTag

    # Check if already installed
    if (-not $Upgrade -and (Test-RemotexInstalled)) {
        $current = Get-InstalledVersion
        Write-WarningMsg "remotex $current is already installed at $(Get-Command $REMOTEX_BIN).Source"
        Write-Info "Use -Upgrade to update to $versionTag"
        exit 0
    }

    # Build download URL
    $url = Get-DownloadUrl -VersionTag $versionTag -Asset $assetName
    Write-Info "Downloading $assetName from $url..."

    # Download to temp file
    $tmpDir = [System.IO.Path]::GetTempPath()
    $binaryTmp = Join-Path $tmpDir "remotex-download.exe"
    try {
        Invoke-WebRequest -Uri $url -OutFile $binaryTmp -TimeoutSec 60 -ErrorAction Stop
    } catch {
        Write-ErrorMsg "Download failed: $($_.Exception.Message)"
        exit 1
    }

    # Determine install directory
    $installDir = $InstallDir
    if (-not (Test-Path $installDir)) {
        try {
            New-Item -ItemType Directory -Path $installDir -Force -ErrorAction Stop | Out-Null
        } catch {
            # Fall back to user-local
            $installDir = Join-Path $env:LOCALAPPDATA "remotex"
            New-Item -ItemType Directory -Path $installDir -Force -ErrorAction SilentlyContinue | Out-Null
            Write-Info "Using user install dir: $installDir"
        }
    }

    $target = Join-Path $installDir $REMOTEX_BIN
    Copy-Item $binaryTmp $target -Force

    # Verify
    if (-not (Test-Path $target)) {
        Write-ErrorMsg "Installation failed: $target was not created."
        exit 1
    }

    Write-Info "remotex $versionTag installed to $target"
    Write-Info "Add $installDir to your PATH if it is not already:"
    Write-Info "  [Environment]::SetEnvironmentVariable('PATH', [Environment]::GetEnvironmentVariable('PATH', 'User') + ';$installDir', 'User')"

    # Show version
    try {
        $verOut = & $target --version 2>$null
        Write-Info "Version: $verOut"
    } catch {}
}

#===============================================================================
# Main
#===============================================================================

if ($Uninstall) {
    Uninstall-Remotex
} else {
    Install-Remotex -Version $Version
}
