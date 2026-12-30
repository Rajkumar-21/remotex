#!/usr/bin/env bash
#
# remotex - Installer / Upgrader / Uninstaller
#
# Installs remotex from GitHub Releases on Linux and macOS.
#
# Usage:
#   curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh
#   curl -sSfL ... | sh -s -- --version v0.1.0
#   curl -sSfL ... | sh -s -- --upgrade
#   curl -sSfL ... | sh -s -- --uninstall
#
set -euo pipefail

REMOTEX_REPO="Rajkumar-21/remotex"
REMOTEX_BIN="remotex"
REMOTEX_INSTALL_DIR="${REMOTEX_INSTALL_DIR:-/usr/local/bin}"
REMOTEX_VERSION="${REMOTEX_VERSION:-}"
REMOTEX_ACTION="install"   # install | upgrade | uninstall

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

log_info()  { printf '[remotex] %s\n' "$*"; }
log_warn()  { printf '[remotex] \033[33mwarning:\033[0m %s\n' "$*" >&2; }
log_error() { printf '[remotex] \033[31merror:\033[0m %s\n' "$*" >&2; }

have_command() { command -v "$1" >/dev/null 2>&1; }

# Detect OS
detect_os() {
  case "$(uname -s)" in
    Linux*)  echo "linux" ;;
    Darwin*) echo "darwin" ;;
    *)       log_error "Unsupported OS: $(uname -s)"; exit 1 ;;
  esac
}

# Detect architecture
detect_arch() {
  case "$(uname -m)" in
    x86_64|amd64) echo "x86_64" ;;
    aarch64|arm64) echo "aarch64" ;;
    *) log_error "Unsupported architecture: $(uname -m)"; exit 1 ;;
  esac
}

# Map to the GitHub release asset name built by .github/workflows/release.yml
asset_name_for() {
  local os="$1" arch="$2"
  case "$os" in
    linux)  echo "remotex-${arch}-unknown-linux-musl" ;;
    darwin) echo "remotex-${arch}-apple-darwin" ;;
    *)      log_error "No release asset for OS: $os"; exit 1 ;;
  esac
}

# Download URL for a given version + asset
download_url_for() {
  local version="$1" asset="$2"
  echo "https://github.com/${REMOTEX_REPO}/releases/download/${version}/${asset}"
}

# Fetch latest release tag from GitHub
fetch_latest_tag() {
  local url="https://api.github.com/repos/${REMOTEX_REPO}/releases/latest"
  if have_command curl; then
    curl -sSfL "${url}" | grep '"tag_name":' | sed -E 's/.*"tag_name": "([^"]+)".*/\1/' | head -n1
  elif have_command wget; then
    wget -qO- "${url}" | grep '"tag_name":' | sed -E 's/.*"tag_name": "([^"]+)".*/\1/' | head -n1
  else
    log_error "Neither curl nor wget is available."
    exit 1
  fi
}

# Check if remotex is already installed
is_installed() {
  command -v "${REMOTEX_BIN}" >/dev/null 2>&1
}

# Get installed version
installed_version() {
  if is_installed; then
    "${REMOTEX_BIN}" --version 2>/dev/null | sed -E 's/.*([0-9]+\.[0-9]+\.[0-9]+).*/\1/' || echo "unknown"
  else
    echo "not installed"
  fi
}

# ---------------------------------------------------------------------------
# Actions
# ---------------------------------------------------------------------------

do_uninstall() {
  log_info "Uninstalling remotex..."
  if ! is_installed; then
    log_warn "remotex is not installed."
    return 0
  fi

  local bin_path
  bin_path="$(command -v "${REMOTEX_BIN}")"
  local target="${REMOTEX_INSTALL_DIR}/${REMOTEX_BIN}"

  # Try the install dir first, then fall back to whatever is on PATH
  if [ -f "$target" ] && [ -w "$target" ] || [ -w "$(dirname "$target")" ]; then
    rm -f "$target"
    log_info "Removed ${target}"
  elif [ -w "$bin_path" ] || [ -w "$(dirname "$bin_path")" ]; then
    rm -f "$bin_path"
    log_info "Removed ${bin_path}"
  else
    log_error "Cannot remove ${bin_path} (permission denied). Try with sudo."
    exit 1
  fi

  log_info "remotex uninstalled successfully."
}

do_install_or_upgrade() {
  local action="$1"
  local version="$2"

  # Resolve version
  if [ -z "$version" ]; then
    log_info "Fetching latest remotex release..."
    version="$(fetch_latest_tag)"
    if [ -z "$version" ]; then
      log_error "Could not determine latest release version."
      exit 1
    fi
    log_info "Latest version: ${version}"
  fi

  # Strip leading 'v' if present for display, keep it for URLs
  local version_tag="$version"
  if [[ "$version" != v* ]]; then
    version_tag="v${version}"
  fi

  # Check if already installed at this version
  if [ "$action" = "install" ] && is_installed; then
    local current
    current="$(installed_version)"
    log_warn "remotex ${current} is already installed at $(command -v "${REMOTEX_BIN}")"
    log_info "Use --upgrade to update to ${version_tag}"
    exit 0
  fi

  # Detect target
  local os arch asset
  os="$(detect_os)"
  arch="$(detect_arch)"
  asset="$(asset_name_for "$os" "$arch")"

  local url
  url="$(download_url_for "$version_tag" "$asset")"
  log_info "Downloading ${asset} from ${url}..."

  # Download to a temp file
  local tmp_dir binary_tmp
  tmp_dir="$(mktemp -d)"
  trap 'rm -rf "$tmp_dir"' EXIT
  binary_tmp="${tmp_dir}/${REMOTEX_BIN}"

  if have_command curl; then
    curl -sSfL --retry 3 --connect-timeout 30 -o "$binary_tmp" "$url"
  elif have_command wget; then
    wget -q --tries=3 --timeout=30 -O "$binary_tmp" "$url"
  else
    log_error "Neither curl nor wget is available."
    exit 1
  fi

  chmod +x "$binary_tmp"

  # Determine install directory
  local install_dir="$REMOTEX_INSTALL_DIR"
  if [ ! -d "$install_dir" ] || [ ! -w "$install_dir" ]; then
    install_dir="${HOME}/.local/bin"
    mkdir -p "$install_dir"
    log_info "Using user install dir: ${install_dir}"
  fi

  local target="${install_dir}/${REMOTEX_BIN}"
  cp -f "$binary_tmp" "$target"
  chmod +x "$target"

  # Verify
  if ! command -v "${REMOTEX_BIN}" >/dev/null 2>&1 && [ ! -x "$target" ]; then
    log_error "Installation failed: ${target} is not executable."
    exit 1
  fi

  log_info "remotex ${version_tag} installed to ${target}"
  log_info "Add ${install_dir} to your PATH if it is not already:"
  log_info "  export PATH=\"\${PATH}:${install_dir}\""

  # Show version
  if "$target" --version >/dev/null 2>&1; then
    log_info "Version: $("$target" --version 2>/dev/null)"
  fi
}

# ---------------------------------------------------------------------------
# Argument parsing
# ---------------------------------------------------------------------------

while [ $# -gt 0 ]; do
  case "$1" in
    --version)
      REMOTEX_VERSION="${2:-}"
      shift 2
      ;;
    --upgrade)
      REMOTEX_ACTION="upgrade"
      shift
      ;;
    --uninstall)
      REMOTEX_ACTION="uninstall"
      shift
      ;;
    --install-dir)
      REMOTEX_INSTALL_DIR="${2:-}"
      shift 2
      ;;
    --help|-h)
      cat <<EOF
Usage: install.sh [options]

Options:
  --version VERSION   Install a specific version (e.g. v0.1.0)
  --upgrade           Upgrade remotex to the latest version
  --uninstall         Remove remotex
  --install-dir DIR   Install directory (default: /usr/local/bin)
  --help, -h          Show this help

Environment variables:
  REMOTEX_REPO        GitHub repo (default: Rajkumar-21/remotex)
  REMOTEX_INSTALL_DIR Install directory (default: /usr/local/bin)
  REMOTEX_VERSION     Version to install

Examples:
  curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh
  curl -sSfL ... | sh -s -- --version v0.1.0
  curl -sSfL ... | sh -s -- --upgrade
  curl -sSfL ... | sh -s -- --uninstall
EOF
      exit 0
      ;;
    *)
      log_error "Unknown option: $1"
      exit 1
      ;;
  esac
done

# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------

case "$REMOTEX_ACTION" in
  uninstall)
    do_uninstall
    ;;
  install|upgrade)
    do_install_or_upgrade "$REMOTEX_ACTION" "$REMOTEX_VERSION"
    ;;
  *)
    log_error "Unknown action: $REMOTEX_ACTION"
    exit 1
    ;;
esac
