# Changelog

All notable changes to **Discow** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.0.0] - 2026-12-01

### Added
- **Parallel, Junction-Safe Scanner**: Concurrent drive and folder scanning that skips NTFS junctions and symlinks to avoid double-counting and loops.
- **Async Per-Drive Scanning & Caching**: Switch between drives while scans run; results are cached per drive for instant switching.
- **Visual Storage Breakdown**: Interactive Donut and Stacked Bar charts, breadcrumb navigation, and animated Largest Folders / Largest Files rankings.
- **Safe Quick Cleanup**: Detection of Windows Temp, package manager caches, app/browser caches, and verified build artifacts (`target`, `node_modules`, `.next`, …) with project-marker and runtime-directory guards.
- **Explorer View**: Virtualized, expandable directory tree with per-item sizes, safety badges, Open in File Explorer, and Move to Recycle Bin.
- **Recycle Bin Section**: Recycle Bin item count and size in the sidebar, with a confirmed Empty Recycle Bin action.
- **Safety Model**: Protected System, Read-Only App, User Manageable, and Cleanable classes; all deletions go through the Windows Recycle Bin via a 3-stage modal (Confirm → Progress → Summary).
- **Keyboard Shortcuts**: `Alt+←` / `Backspace` to navigate up, `F5` to refresh drives, `Esc` to dismiss dialogs.
- **Windows Packaging**: Portable `.zip` and Inno Setup per-user installer, both with SHA-256 checksums, published automatically by GitHub Actions on `v*` tags.
