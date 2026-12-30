# Changelog

All notable changes to remotex are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Initial public release of remotex agentless remote task runner
- SSH transport for Linux/Unix targets (system `ssh`/`scp`, key-based auth)
- WinRM transport for Windows targets (winrm-rs, NTLM auth, HTTP/HTTPS)
- YAML inventory with host groups and per-host credentials
- Concurrent execution with bounded semaphore (default 10)
- File put/fetch from local, Azure Blob, Azure File Share, AWS S3, HTTPS
- Web UI server (Axum) with encrypted credentials at rest (AES-256-GCM)
- Built-in tasks: ping, disk, osinfo
- Release pipeline: GitHub Actions builds Linux (musl) and Windows (msvc)
- Install scripts: `install.sh` (Linux/macOS), `install.ps1` (Windows)
- Documentation site (MkDocs + Material) on GitHub Pages

### Changed

- N/A

### Deprecated

- N/A

### Removed

- N/A

### Fixed

- N/A

### Security

- Credentials never stored in plaintext; AES-256-GCM field-level encryption
- SSH private keys written to temp files only, never to disk permanently

## [0.1.0] - 2026-12-30

### Added

- Initial release: remotex 0.1.0
- SSH transport (Linux/Unix) and WinRM transport (Windows)
- Inventory YAML with groups
- File put/fetch with cloud storage sources
- Web UI server with AES-256-GCM encrypted credentials
- Built-in tasks: ping, disk, osinfo
- GitHub Actions release pipeline with checksums
- Install/upgrade/uninstall scripts for Linux, macOS, Windows
- MkDocs documentation site on GitHub Pages

[Unreleased]: https://github.com/Rajkumar-21/remotex/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Rajkumar-21/remotex/releases/tag/v0.1.0
