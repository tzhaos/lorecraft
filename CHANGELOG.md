# Changelog

All notable changes to **LoreCraft** will be documented in this file.

## [0.2.1] - 2026-12-04

### Added — Built-in Multi-Threaded Self-Updater (`craft-updater` + `craft-shell-ui`)
- **Shared `craft-updater` Integration (`tzhaos/craft-libs-ext@c25f185`)**:
  - Added multi-threaded resumable HTTPS release downloads with Pause / Resume / Cancel, HTTPS mirror + automatic GitHub fallback, SHA-256 verification, and transactional Windows Portable ZIP/MSI self-updating with automatic rollback (`--finish-update-v2` detached helper mode).
  - Added persisted `UpdatePrefs` (`max_threads`, `include_prereleases`, `mirror_prefix`) in `LoreCraftConfig`.
  - Added the **Settings → Updates** workbench section, floating bottom-right update toast (`craft-shell-ui::updater_ui`), Command Palette entry, and complete Simplified Chinese (`zh`) translations.
  - Wired `NativeShellDriver::on_exit` and `close_requested` to launch any staged post-exit update helper seamlessly.

## [0.2.0] - 2026-12-04

### Added — ArtCraft v5 Floating-Island Workbench, Shared `craft-shell-ui` & Multi-Format Visual Structural Diff
- **Unified ArtCraft v5 Floating-Island Shell (`craft-shell-ui` via `tzhaos/craft-libs-ext@12781e8`)**:
  - Migrated LoreCraft onto the shared `craft-shell-ui` architecture with a `36px` seamless floor-colored top titlebar (`#ECEFF4` Light / `#111216` Dark), native Windows 11 Light/Dark caption theming, `6px` outer gutters, and `6px` draggable split gutters (`show_split_gutter`).
  - Introduced the **2-Island Changes Workbench** and **3-Island History & DAG View** (DAG Island + Changed Files Island + Snapshot Preview Island), with crisp `8px` rounded island corners (`show_craft_island`) and transparent `26px` per-island footers replacing the legacy global bottom bar.
  - Replaced bloated overlays with a compact auto-height `Ctrl+K` Command Palette and natural-height centered `CraftSettingsShell`.
  - Unified all active states (tabs, segmented switches, filter pills, settings selectors) onto the calm **Soft Cobalt Studio** palette with zero harsh black/inverted pills.
- **Rich Multi-Format Preview & Synchronized Visual Structural Diff (`craft-preview` + `craft-preview-ui`)**:
  - Added synchronized dual-pane visual structural diff for **Word (`.docx`)** and **Markdown (`.md`)** with 2D math and OOXML chart rendering.
  - Added **16:9 PPTX Slide Canvas** visual diff, **Excel multi-sheet formula** visual diff, and **PDF page-by-page** visual diff.
  - Converted document mode switching (`[Visual Diff | Preview | Text]`) to a compact Lucide Icon Segmented Switch (`Columns2 | BookOpen | CodeXml`) with hover tooltips.
- **Sidebar & Commit Composer Refinements**:
  - Restored the tactile `38px` segmented `[Changes N | History]` switch flush-aligned with the right inspector header.
  - Replaced fixed category chips with a real **`Icon::ListFilter` Filter Popover** supporting multi-dimensional filtering by Change Status (`Added` / `Modified` / `Deleted`), `Staged only`, and dynamically discovered file extensions from the live workspace.
  - Separated Commit Summary (vertically centered `28px` input) and Description (4-row textarea) into two distinct rounded input fields, and adopted mineral-harmonized Material file & folder icons (`craft-icons`) plus monochrome hairline format tags.

## [0.1.1] - 2026-12-03

### Improved — Brand Logo Redesign, Shared `craft-icons` (`lucide-icons` + Material File Icons) & Compact Icon Toolbars
- **High-Contrast Cobalt L-Branch Brand Logo (`assets/app-icon/`)**:
  - Redesigned LoreCraft's app icon into a deep Cobalt-to-Midnight squircle with an unmistakable white L-trunk and glowing cyan HEAD branch node, paired with an optically boosted small-size variant (`lorecraft-small.svg`) for crisp 16–32px titlebar and taskbar readability.
- **Shared `craft-icons` Integration (`tzhaos/craft-libs-ext@6a19b3c`)**:
  - Replaced hand-drawn/hardcoded UI icons with official `lucide-icons 1.86` (ISC / MIT) via bundled TTF font registration.
  - Added 67 curated full-color MIT-licensed VS Code Material Icon Theme file and open/closed folder SVGs across the sidebar file tree, diff toolbars, document preview, binary inspector, and folder wall.
- **Compact Lucide Icon Toolbars & Overflow Fix**:
  - Replaced verbose text buttons across the titlebar, text diff (`Columns2 | AlignJustify`, `Copy`), 4-mode image diff (`Columns2 | SlidersHorizontal | Layers | Grid2x2`, `Fit`, `Restore`, `Info`), document preview (`BookOpen | CodeXml`, `Copy Text`), CSV filter (`ListFilter`), folder wall (`Trash2`), revision header (`Branch`, `RotateCcw`, `GitMerge`), file history rows (`Eye`, `RotateCcw`), and commit composer (`Tag`, `Plus`) with clean Lucide icon buttons and hover tooltips.
  - Truncated long commit summaries in the History Revision header so trailing action icons never overflow off-screen.

## [0.1.0] - 2026-12-03

### Highlights
- **Pure-Rust Desktop Client for Epic Games Lore VCS**: Native `egui` + `craft-ui` workbench with zero Electron/webview overhead and strict `#![forbid(unsafe_code)]` safety gates.
- **Signature Dual-Theme Studio UI (EN / 简体中文)**:
  - ArtCraft Studio Light and Pro Dark themes synchronized via `craft-theme-store`, with a signature Dark Graphite top titlebar across both themes.
  - Full English and Simplified Chinese (`zh-CN`) localization via `craft-i18n`.
  - Fast `nucleo-matcher` fuzzy Command Palette (`Ctrl+K`), branch manager, repository switcher, and unified Repository Management sheet (`.loreignore`, Sparse View, Storage & Health, Server & Locks).
- **Rich Multi-Format Preview & Visual Diff (`tzhaos/craft-libs-ext` + `storytold/craft-libs`)**:
  - Side-by-side and unified text diff with 40+ language syntax highlighting (`craft-syntax` / `syntect`) and 17-encoding auto-detection (`craft-encoding`), plus a 256 KB forced-text escape hatch for unfamiliar text formats.
  - Native read-only document preview for Markdown (`.md`), Word (`.docx` / `.doc` / `.rtf`), Spreadsheets (`.xlsx` / `.xls` / `.ods`), Presentations (`.pptx`), and PDF (`.pdf`).
  - 4-mode visual image diff (**Side-by-Side**, **Interactive Swipe**, **Onion Skin**, **Pixel Diff Heatmap**) supporting 25+ raster/game/VFX/PSD/SVG formats with live PSNR, SSIM, and EXIF/TIFF metadata.
  - Structured CSV cell diff and dataset folder aggregation thumbnail wall.
- **Headless CLI & Path-Confined MCP Server**:
  - `lorecraft-cli` automation CLI and stdio MCP server enforcing `--automation-read-root` and `--automation-write-root` confinement.
- **Windows Packaging & Release Pipeline**:
  - Automated Windows x64 Portable ZIP + WiX 5 MSI installer (`packaging/windows/package.ps1` & `.github/workflows/release.yml`).
