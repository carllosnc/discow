# Discow — Design Document

**Date:** 2026-11-30  
**Target Platform:** Windows 10 / 11 (`x86_64-pc-windows-msvc`) first; cross-platform & SMART health deferred to future phases  
**Tech Stack:** Rust + GPUI (`gpui` / `gpui_platform`) + `gpui-component`  
**UI Language:** English (v1)

---

## 1. Intent & Why

Managing disk space on Windows often means choosing between clunky legacy utilities or treemap tools full of thousands of tiny, unreadable rectangles that mix critical OS files with user data. **Discow** is a native desktop application built in Rust and GPUI to give a fast, objective, chart-driven view of what is actually consuming space on the machine's drives, highlight heavy files and cleanable clutter, and let the user reclaim space safely without risking the operating system.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals (v1)
- **Drive overview:** Detect local drives/volumes on Windows and show capacity breakdown (Free, Manageable Used, System / Protected).
- **Fast, non-blocking disk scanning:** Scan drives or specific folders in background threads with live progress and cancellation, without requiring Administrator (UAC) elevation on startup.
- **Strict OS safety:** Essential Windows OS files and directories are classified as `ProtectedSystem` and are **never** shown in charts/rankings or deletable. Installed application directories (`Program Files`, `Program Files (x86)`) are classified as `ReadOnlyApp`—visible in charts/rankings for visibility into heavy apps/games, but strictly non-deletable from Discow.
- **Objective chart-based visualization:** Replace noisy treemaps with clear, interactive charts (Sunburst/Donut breakdown of current scope + Horizontal Bar rankings for heaviest folders and files + volume stacked bar) synchronized with a drill-down explorer.
- **Guided quick cleanup ("Quick Cleanup"):** Detect well-known reclaimable targets (e.g., Rust `target/`, `node_modules/`, Windows `%TEMP%`, build/package caches) with preview, selection, and safe deletion to the Windows Recycle Bin.
- **Future-ready architecture:** Isolate Windows-specific scanning and future SMART/physical health behind clean traits (`DiskScanner`, `DiskHealthProvider`).

### Non-Goals (v1)
- **Physical disk health / SMART monitoring:** Temperature, wear level, bad sectors, TBW (planned for v2 via `DiskHealthProvider`).
- **macOS / Linux support:** Windows is the immediate priority; cross-platform backends come later.
- **Byte-level duplicate file finder:** Hashing every file for deduplication is out of scope for v1.
- **Background daemon / automatic scheduled deletion:** All cleanup actions are user-initiated and explicitly confirmed.
- **Permanent deletion fallback:** No permanent `Remove-Item` / `fs::remove_dir_all` bypass in v1; if the Windows Recycle Bin rejects an item, Discow warns the user and offers "Open in Explorer" instead.
- **Partition management or moving OS/installed programs:** Discow inspects and cleans; it does not resize partitions or migrate registry-bound apps.

### Anti-Goals
- **Never** expose `C:\Windows`, `pagefile.sys`, `hiberfil.sys`, or `System Volume Information` as "wasted space" to be deleted.
- **Never** permanently delete files outside the Windows Recycle Bin.
- **Never** freeze the GPUI render loop during scanning or deletion.
- **Never** require Administrator privileges just to launch and use the core app.

---

## 3. Constraints

- **OS:** Windows 10 / Windows 11 (`x86_64-pc-windows-msvc`).
- **Toolchain:** Rust (`1.99+`), Cargo workspace.
- **UI Framework:** Native GPUI (`gpui`, `gpui_platform`) with `gpui-component` for standard UI primitives (tables, tabs, dialogs, inputs) and `gpui::canvas` for custom charts. Exact compatible versions must be pinned in the workspace `Cargo.toml` because GPUI is pre-1.0.
- **UI Language:** English only in v1 (no i18n framework required for v1).
- **Permissions:** Runs as a standard user; gracefully skips access-denied system directories without crashing or stalling.

---

## 4. Approaches Considered

1. **Modular Cargo Workspace (`discow-core` + `discow-win` + `discow-ui`) with Hybrid Scan & `gpui` + `gpui-component` *(Selected)***
   - Separates platform-agnostic tree/safety/cleanup logic (`discow-core`), Windows OS integration (`discow-win`), and GPUI presentation (`discow-ui`).
   - Uses parallel filesystem traversal by default (no UAC needed, works on NTFS/exFAT/USB/subfolders) while keeping the `DiskScanner` trait ready for an optional elevated NTFS `$MFT` backend later.
   - Uses `gpui-component` for virtualized tables, dialogs, and controls, plus `gpui::canvas` for custom charts.
   - *Trade-off:* Requires pinning compatible `gpui` + `gpui-component` revisions, but avoids weeks of UI widget boilerplate and keeps core logic 100% unit-testable headless.

2. **Monolithic Single Crate with Pure Raw GPUI**
   - Builds every table, scrollbar, modal, and input from scratch on raw `gpui`.
   - *Trade-off:* Zero external UI-kit dependency risk, but slows down delivery significantly with UI plumbing.

3. **Windows Admin-Only via Direct NTFS `$MFT`**
   - Forces UAC elevation on launch to read `$MFT` directly for ~2s full-drive scans.
   - *Trade-off:* Fastest raw NTFS scan, but creates daily UAC friction and fails on non-NTFS drives (FAT32/exFAT pendrives, network shares) or isolated folder scans without a traversal fallback.

---

## 5. Architecture & Key Decisions

### 5.1 Workspace Layout
- `crates/discow-core`:
  - `SizeTree`: Compact arena-allocated tree indexed by `NodeId(u32)` storing file/dir metadata, parent/child links, logical size, file count, `SafetyClass`, and a `deleted` tombstone flag. *(Design call: supports live tombstoning with bottom-up size and file-count subtraction after a successful deletion so charts, rankings, and Quick Cleanup update immediately without forcing a full rescan.)*
  - `SafetyClassifier`: Path and attribute rules classifying nodes into `ProtectedSystem`, `ReadOnlyApp`, `UserManageable`, or `CleanableTarget`.
  - `CleanupRules`: Heuristic detector for reclaimable developer/temp folders (`target`, `node_modules`, `.venv`, `__pycache__`, `%TEMP%`, etc.).
  - Traits: `DiskScanner` (streaming scan events + cancellation) and `DiskHealthProvider` (stubbed/future trait for v2 SMART data).
- `crates/discow-win`:
  - Volume enumeration (drive letter, label, filesystem type, total/free bytes via Win32 APIs).
  - Parallel filesystem scanner (`jwalk` or Win32 `FindFirstFileExW`) with **reparse point / junction protection** (`FILE_ATTRIBUTE_REPARSE_POINT`) so Windows junctions (e.g., `Documents and Settings`, `Application Data`) are never followed into infinite loops or double-counted.
  - Safe deletion via `trash` crate (Windows Recycle Bin).
  - Native "Open in Explorer" action.
- `crates/discow-ui`:
  - GPUI application entry point (`gpui_platform::application()`), theme/state management, background scan bridge, custom `gpui::canvas` charts, and views built with `gpui-component`.

### 5.2 Safety & Protection Model
Safety classification governs both **visibility** and **deletability** (`discow-core` enforces deletion blocks as defense in depth):
- **`ProtectedSystem` (Hidden from charts/rankings & Non-deletable):**
  - `C:\Windows` (and `System32`, `WinSxS`, etc. on the OS drive)
  - `System Volume Information`, `$Recycle.Bin`, `Recovery`, `Boot`
  - Root system files: `pagefile.sys`, `hiberfil.sys`, `swapfile.sys`, `DumpStack.log.tmp`
- **`ReadOnlyApp` (Visible in charts/rankings & Non-deletable):**
  - `C:\Program Files`, `C:\Program Files (x86)`
  - Shown in charts, Top Heavy lists, and Explorer with a read-only/locked badge so users can spot heavy installed apps/games, while deletion actions are disabled (only "Open in Explorer" is available).
- **`UserManageable` & `CleanableTarget` (Visible & Deletable to Recycle Bin):**
  - All other user files and detected cleanup targets (`target/`, `node_modules/`, temp/caches, etc.).
- **Volume Capacity Bar Accounting** *(Design call)*:
  - Before a full-drive scan completes (or when scanning only a subfolder), the Volume Capacity Bar renders 2 segments: `Used` (`Total - Free`) and `Free`.
  - After a full-drive scan completes, the Volume Capacity Bar renders 3 segments: `Visible / Manageable` (scanned non-protected bytes), `System / Protected & Unreadable` (computed as `(Total - Free) - Visible`), and `Free`, ensuring segments always sum to `Total Capacity` even when access-denied directories are skipped.
- **Deletion Policy (Recycle Bin Only):**
  - All deletions use `trash::delete` (Windows Recycle Bin) after an explicit confirmation dialog showing target path(s) and total size to be reclaimed.
  - Permanent deletion is **forbidden** in v1. If `trash::delete` fails (e.g., item exceeds Recycle Bin size limit or is on an exFAT/FAT32 drive without a Recycle Bin), Discow displays a clear warning explaining why and offers an **"Open in Explorer"** button.

### 5.3 Objective Chart-Based Visualization & UI Flow (English)
Visual direction: **Flat, low-wrapper dark UI** (divider-driven layout using `1px` hairline splitters, typography, and spacing instead of nested bordered cards or per-row boxes).
1. **Top Bar (Drive Selector & Volume Health):**
   - Borderless drive selector pills (`C:`, `D:`, etc.) integrated directly into the header strip with a `1px` bottom divider, showing drive letter, label, and the segmented capacity bar.
   - Action buttons: **Scan Drive**, **Scan Folder…**, **Cancel**.
2. **Main Workspace (3 Focused Views / Tabs):**
   - **Overview (Charts & Top Offenders):**
     - **Breadcrumb bar** to navigate up/down folders.
     - **2-Column Divider Split** (a single `1px` vertical divider, no outer card wrappers):
       - **Left — Sunburst / Donut Chart** (custom `gpui::canvas`) directly on the main canvas: Shows the top N largest subdirectories/categories in the current path plus an aggregated `"Other"` slice, with a lightweight `Donut | Stacked Bar` toggle. Clicking a slice drills down into that folder; hovering shows exact size, percentage, and item count. `ReadOnlyApp` slices display a lock indicator.
       - **Right — Horizontal Bar Rankings:** Clean, unboxed rows separated by whitespace and subtle hover highlights (no per-row border boxes), with proportional fill bars for **Heaviest Folders** and **Largest Files** in the current scope, plus quick actions (**Open in Explorer**, and **Move to Recycle Bin** when deletable).
   - **Quick Cleanup:**
     - Categorized summary of detected `CleanableTarget` items (e.g., *Build Artifacts (`target`, `node_modules`)*, *Windows Temp*, *Caches*).
     - Checkboxes, total reclaimable size counter, and a single confirmed **"Move Selected to Recycle Bin"** button.
   - **Explorer (Tree Table):**
     - Virtualized hierarchical table synchronized with the current breadcrumb/chart selection for inspecting deep directory paths line by line.
   - *(Future v2 Tab)*: **Disk Health (SMART)** — cleanly pluggable via `DiskHealthProvider`.

---

## 6. Left to the Builder

- Pinning exact compatible versions of `gpui`, `gpui_platform`, and `gpui-component` (verifying compilation on Windows `x86_64-pc-windows-msvc`).
- Exact color tokens, typography, and `gpui::canvas` geometry/hit-testing math for the Sunburst/Donut and bar charts.
- Async bridge implementation between `discow-win` worker threads (`crossbeam`/`std::sync::mpsc` or `smol`/`tokio` channels) and GPUI's `AsyncApp` UI updates (throttled progress updates, e.g., every 100ms, to keep 60–120 FPS).
- Choosing between `jwalk` vs direct Win32 `FindFirstFileExW` for the initial parallel scanner implementation.
- Unit tests for `SizeTree` aggregation and tombstoning, `SafetyClassifier` rules, junction/reparse-point skipping, and `CleanupRules` matching.
