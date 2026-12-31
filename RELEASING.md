# Release Process

remotex follows enterprise-grade release practices: semantic versioning,
changelog-driven releases, signed provenance, and checksum-verified assets.

## Versioning

We follow [Semantic Versioning](https://semver.org/) (SemVer):

- `MAJOR.MINOR.PATCH` — e.g. `v0.1.0`, `v1.2.3`
- Breaking changes → bump MAJOR
- New features → bump MINOR
- Bug fixes → bump PATCH

All releases are tagged as `v*` (e.g. `git tag v1.0.0`).

## Release branches

- `main` — primary development branch. Every push to `main` that touches
  `docs/`, `mkdocs.yml`, or `.github/workflows/deploy.yml` deploys the
  documentation site via GitHub Pages.
- `release/*` — optional release candidate branches for stabilization before
  a major/minor release.

## Release workflow

### 1. Prepare the release

```bash
# On main, ensure CHANGELOG.md has an "Unreleased" section populated
git checkout main
git pull
```

Update `CHANGELOG.md`:
- Move entries from `[Unreleased]` into a new versioned section
- Set the release date
- Add `[X.Y.Z]: https://github.com/.../compare/...` links at the bottom

Update `Cargo.toml` version if needed:
```toml
version = "1.0.0"
```

Commit the changelog/version changes:
```bash
git add CHANGELOG.md Cargo.toml
git commit -m "chore: prepare release v1.0.0"
```

### 2. Tag the release

```bash
git tag v1.0.0
git push origin v1.0.0
```

Pushing a `v*` tag triggers the **Build & Release** GitHub Actions workflow
(`.github/workflows/release.yml`), which:

1. Builds release binaries in parallel for all supported platforms:
   - Linux x86_64 (static musl)
   - macOS x86_64 (Intel)
   - macOS aarch64 (Apple Silicon)
   - Windows x86_64 (msvc)
2. Verifies each binary runs (`--version`)
3. Generates SHA256 checksums for every asset
4. A single release job then creates a **draft** GitHub Release with:
   - Release notes
   - Install instructions (Linux/macOS + Windows)
   - Checksum verification commands
   - All binaries + `.sha256` files attached

### 3. Review and publish

The release is created as a **draft**. A maintainer should:

1. Go to https://github.com/Rajkumar-21/remotex/releases
2. Review the draft release notes and attached assets
3. Verify the checksums match what you expect
4. Click **Publish release**

Once published, users can install:

```bash
# Linux / macOS
curl -sSfL https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.sh | sh -s -- --version v1.0.0

# Windows (PowerShell)
irm https://raw.githubusercontent.com/Rajkumar-21/remotex/main/install.ps1 | iex -- -Version v1.0.0
```

### 4. Post-release

- Announce the release to users/teams
- Update any internal deployment playbooks
- Monitor for issues; patch releases (`v1.0.1`) follow the same process

## Asset verification

Every release asset has a corresponding `.sha256` checksum file. Verify before
installing:

```bash
sha256sum -c remotex-x86_64-unknown-linux-musl.sha256
```

## Rollback

If a release is defective:

1. Unpublish the GitHub Release (or mark it as prerelease/hidden)
2. Users on the previous version can continue using it
3. Publish a patch release (`v1.0.1`) with the fix

## Documentation release

The MkDocs documentation site deploys separately via
`.github/workflows/deploy.yml` on pushes to `main`. It is not tied to the
versioned release tags.
