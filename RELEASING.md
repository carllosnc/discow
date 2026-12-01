# Release Guide — Discow

This document defines the standard release workflow for **Discow**. Contributors and AI agents must follow it when preparing, verifying, and publishing releases.

## 1. Lifecycle

```text
[1. Quality Gates] ➔ [2. Version Bump & Changelog] ➔ [3. PR & Merge to main] ➔ [4. Local Packaging Smoke Test] ➔ [5. Tag & CI/CD] ➔ [6. Publish Draft]
```

Pushing a tag matching `v*` triggers `.github/workflows/release.yml`, which validates the code, builds the Windows artifacts, and attaches them to a **draft** GitHub Release.

## 2. Branching

1. Prepare releases on a dedicated branch: `release/vX.Y.Z`.
2. Merge it into `main` through a Pull Request **before** tagging.
3. Tags must always point to a commit on `main`. Never tag unmerged branches.

## 3. Versioning & Tag Syntax

Discow follows [Semantic Versioning 2.0.0](https://semver.org/).

- **Allowed**: `v<MAJOR>.<MINOR>.<PATCH>` (e.g. `v1.0.0`, `v1.0.1`, `v1.1.0`).
- **Prohibited**: `v1.0`, `v.1`, `1.0.0`, `release-1.0.0`.

> [!IMPORTANT]
> The release workflow fails if the tag does not match `version` in `[workspace.package]` of the root `Cargo.toml`. Artifact names are derived from it: `discow-vX.Y.Z-windows-x86_64.zip` and `discow-vX.Y.Z-windows-x86_64-setup.exe`.

## 4. Quality Gates

All must pass with zero errors and zero warnings:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## 5. Version Bump & Changelog

1. **Root `Cargo.toml`**: update the single source of truth (all crates inherit it):
   ```toml
   [workspace.package]
   version = "1.0.0"
   ```
2. **`CHANGELOG.md`**: move items from `[Unreleased]` into a new `## [X.Y.Z] - YYYY-MM-DD` section using [Keep a Changelog](https://keepachangelog.com/) groups: `Added`, `Changed`, `Fixed`, `Removed`, `Security`.
3. Run `cargo check --workspace` so `Cargo.lock` picks up the new version, and commit it.

## 6. Local Packaging Smoke Test

Prerequisites: Rust toolchain and [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`winget install JRSoftware.InnoSetup`).

```powershell
# Portable ZIP + checksum  -> dist/discow-vX.Y.Z-windows-x86_64.zip(.sha256)
./scripts/package.ps1

# Installer + checksum     -> dist/discow-vX.Y.Z-windows-x86_64-setup.exe(.sha256)
./scripts/build-installer.ps1 -SkipBuild
```

Brand assets: when the master artwork changes, regenerate derived files with `./scripts/generate-icon.ps1` (requires ImageMagick) and commit the results in `assets/`.

### Manual checklist
- [ ] `discow.exe` shows the Discow icon and version in *Properties → Details*.
- [ ] App launches without a console window and lists all drives.
- [ ] A full drive scan completes; Overview, Quick Cleanup, and Explorer render correctly.
- [ ] Moving an item to the Recycle Bin works and updates sizes without rescanning.
- [ ] Installer runs without admin rights, creates the Start Menu shortcut, and uninstalls cleanly.

## 7. Publishing

```bash
git checkout main && git pull
git tag -a v1.0.0 -m "Discow v1.0.0"
git push origin v1.0.0
```

The workflow can also be re-run manually via **Actions → Release → Run workflow** with an existing tag.

## 8. Verifying the Release

1. Open `https://github.com/carllosnc/discow/releases` and find the **draft** for the tag.
2. Confirm all 4 assets are attached:
   - `discow-vX.Y.Z-windows-x86_64-setup.exe` + `.sha256`
   - `discow-vX.Y.Z-windows-x86_64.zip` + `.sha256`
3. Paste the matching `CHANGELOG.md` entry into the release notes and click **Publish release**.
