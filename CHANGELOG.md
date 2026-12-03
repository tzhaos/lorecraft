# Changelog

All notable changes to **LoreCraft** will be documented in this file.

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
