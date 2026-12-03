<p align="center">
  <img src="assets/logo/discow-logo.png" alt="discow logo" width="80" height="80">
</p>

<h1 align="center">discow</h1>

<p align="center">A fast, safe Windows disk usage analyzer and cleaner built with <strong>Rust</strong> and <strong>GPUI</strong>.</p>

<p align="center">
  <a href="https://github.com/carllosnc/discow/releases/latest"><img src="https://img.shields.io/github/v/release/carllosnc/discow" alt="Latest Release"></a>
  <a href="https://github.com/carllosnc/discow/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/carllosnc/discow/ci.yml?branch=main&label=CI" alt="CI"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11-0078D4" alt="Windows 10/11">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/carllosnc/discow" alt="License"></a>
</p>

<p align="center">
  <img src="assets/screenshot-overview.jpg" alt="discow overview screenshot" width="100%">
</p>

---

## Features

- **Parallel, Junction-Safe Scanner** — Scans drives and folders concurrently while skipping NTFS junctions/symlinks to avoid double-counting or loops.
- **Async Per-Drive Scanning & Caching** — Switch between drives while a scan is running without losing progress. Results are cached per drive so switching back is instant.
- **Visual Storage Breakdown** — Explore disk usage with an interactive **Donut** chart, **Stacked Bar** view, breadcrumb navigation, and live **Largest Folders** / **Largest Files** rankings.
- **Safe Quick Cleanup** — Automatically detects safe-to-remove caches (**Windows Temp**, **Package Caches**, **App & Browser Caches**) and **Build Artifacts** (`target`, `node_modules`, `.next`, etc.) with strict project-marker and runtime-directory guards to avoid breaking installed programs.
- **Explorer View** — Virtualized, expandable directory tree with per-item sizes, safety badges, and quick actions to open in File Explorer or move to Recycle Bin.
- **Recycle Bin Section** — View current Recycle Bin item count and size directly in the sidebar and empty it with explicit confirmation.

---

## Safety Model

`discow` is designed so you cannot accidentally break Windows or installed applications:

| Safety Class | Examples | Behavior |
| --- | --- | --- |
| **Protected System** | `C:\Windows`, `$Recycle.Bin`, `System Volume Information`, `pagefile.sys` | Excluded from deletion and skipped where unsafe |
| **Read-Only App** | `Program Files`, `Program Files (x86)`, `ProgramData`, `AppData\Local\Packages`, `AppData\Local\Microsoft`, `AppData\Local\Programs` | Shown for visibility with a lock icon; deletion is blocked |
| **User Manageable** | User folders, documents, media, project files | Deletable only after explicit confirmation |
| **Cleanable** | Temp folders, package manager caches (`cargo`, `npm`, `bun`, `gradle`, `nuget`, `pip`, `go-build`), browser/shader caches, verified build artifacts | Surfaced in **Quick Cleanup**; safe caches are pre-selected by default |

- **No silent permanent deletes**: every cleanup or Explorer deletion moves items to the **Windows Recycle Bin** through a 3-stage modal (Confirm → Live Progress → Summary).
- Permanent deletion happens only when you explicitly click **Empty Recycle Bin** and confirm.

---

## Architecture

The workspace is split into three crates:

- [`crates/discow-core`](crates/discow-core) — Arena-based `SizeTree` with O(1) tombstoning, safety classifier, cleanup ruleset, volume capacity modeling, and scanner traits.
- [`crates/discow-win`](crates/discow-win) — Windows implementation using `windows-sys`: volume enumeration, parallel junction-safe scanner, File Explorer integration, and Recycle Bin (`SHQueryRecycleBinW` / `SHEmptyRecycleBinW`) actions.
- [`crates/discow-ui`](crates/discow-ui) — Native GPU-accelerated desktop UI built with [GPUI](https://www.gpui.rs/), bundled **Inter** & **JetBrains Mono** fonts, and **Phosphor Icons**.

---

## Download

Grab the latest build from [GitHub Releases](https://github.com/carllosnc/discow/releases/latest):

- **Installer**: `discow-vX.Y.Z-windows-x86_64-setup.exe` (per-user install, no admin required)
- **Portable**: `discow-vX.Y.Z-windows-x86_64.zip` (extract and run `discow.exe`)

Each asset ships with a `.sha256` checksum.

---

## Getting Started

### Prerequisites

- Windows 10 or Windows 11 (x64)
- [Rust toolchain](https://rustup.rs/) (Edition 2024)

### Build & Run

```powershell
# Clone the repository
git clone https://github.com/carllosnc/discow.git
cd discow

# Run in release mode
cargo run --release -p discow-ui
```

### Run Tests

```powershell
cargo test --workspace
```

### Package

```powershell
./scripts/package.ps1          # portable ZIP -> dist/
./scripts/build-installer.ps1  # Inno Setup installer -> dist/ (requires Inno Setup 6)
```

See [RELEASING.md](RELEASING.md) for the full release procedure and [CHANGELOG.md](CHANGELOG.md) for version history.

---

## License

[MIT](LICENSE)
