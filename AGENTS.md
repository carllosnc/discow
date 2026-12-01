# AGENTS.md — Discow

Guidance for AI agents and contributors working in this repository.

## 1. Project Overview

**Discow** is a fast, safe Windows disk usage analyzer and cleaner built with Rust and GPUI. See [README.md](README.md) for features and the safety model, and [docs/superpowers/specs](docs/superpowers/specs) for the design document.

## 2. Workspace Layout

| Crate | Responsibility |
| --- | --- |
| `crates/discow-core` | Platform-agnostic logic: arena `SizeTree`, safety classifier, cleanup rules, volume math, scanner traits. Fully unit-testable headless. |
| `crates/discow-win` | Windows integration via `windows-sys`: volume enumeration, parallel junction-safe scanner, Explorer and Recycle Bin actions. |
| `crates/discow-ui` | GPUI desktop app (binary `discow`): state, views, charts, theme, embedded fonts and icons. |

Supporting files: `scripts/` (packaging, installer, icon generation), `.github/workflows/` (CI and release), `assets/` (brand artwork).

## 3. Commands

```powershell
cargo run -p discow-ui                 # run the app (debug)
cargo run --release -p discow-ui       # run the app (release)
cargo test --workspace                 # tests
cargo fmt --all                        # format
cargo clippy --workspace --all-targets -- -D warnings   # lint (CI-enforced)
./scripts/package.ps1                  # portable ZIP + SHA256 in dist/
./scripts/build-installer.ps1          # Inno Setup installer + SHA256 in dist/
./scripts/generate-icon.ps1            # regenerate icon.ico/PNGs from assets/icon-1024.png
```

CI enforces `cargo fmt --check`, `cargo clippy -D warnings`, and `cargo test`. Always run them before concluding work.

## 4. Coding Standards

- **Rust edition 2024**. Shared dependencies live in the root `[workspace.dependencies]`; member crates reference them with `{ workspace = true }`. Package metadata (`version`, `edition`, `license`, `authors`) is inherited from `[workspace.package]`.
- **Layering**: keep pure logic in `discow-core`, Win32 calls in `discow-win`, and presentation in `discow-ui`. Add tests to `discow-core` for any new rule or computation.
- **Safety first**: never add permanent deletion paths. All deletions go through the Windows Recycle Bin and an explicit confirmation. Never weaken `ProtectedSystem` / `ReadOnlyApp` classification.
- **Never block the UI thread**: scanning and deletion run on background threads and report back through channels.
- **No `unwrap()`/`expect()` in runtime paths** (startup-time asset loading excepted). Surface errors through status messages.
- **`unsafe`** is restricted to FFI in `discow-win`, and every block needs a `// SAFETY:` comment.
- **Commits** follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat(ui): …`, `fix(core): …`, `chore(release): …`).

## 5. Release Workflow

Follow [RELEASING.md](RELEASING.md) strictly:
- Release prep happens on `release/vX.Y.Z` and is merged into `main` via PR before tagging.
- Tags must be `vMAJOR.MINOR.PATCH` and match `[workspace.package] version`.
- Every user-facing change is recorded in [CHANGELOG.md](CHANGELOG.md) (Keep a Changelog).
- All quality gates must pass with zero warnings before tagging.
