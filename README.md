# LoreCraft

**LoreCraft** is a fast, pure-Rust local desktop visual client for **Epic Games' open-source Lore VCS**, designed for both game developers and academic researchers working with large binary assets, datasets, and image collections.

## Highlights

- **Pure Local Offline Workflow (`lore --offline`)**: Create and manage local repositories with zero server setup, mandatory commit identity guidance, and curated `.loreignore` templates for research datasets and game projects.
- **Fast Native Visual Diffing**:
  - Side-by-side and unified text diffs (`similar`)
  - 4-mode image visual diff (**Side-by-Side**, **Interactive Swipe**, **Onion Skin**, **Pixel Diff Heatmap**) with live **PSNR** & **SSIM** metrics inside a calibrated dark optical viewport
  - Dataset folder aggregation & thumbnail wall for batch image changes
  - Structured CSV cell diff and binary asset inspector
- **Lore-Native Semantics**: Automatic `notify -> lore dirty` file tracking, intent staging checkboxes, structured revision metadata (`key=value`) attached before commit, visual 2-lane DAG branch history, and single-file historical restore via `lore file write`.
- **ArtCraft Dual-Theme Workbench**: First-class **ArtCraft Studio Light** and **ArtCraft Pro Dark** themes built on `craft-ui` and `craft-theme` with Deep Indigo (`#2B458F` / `#3B5BDB`) brand accents and suite theme sync via `craft-theme-store`.
- **Headless CLI & Path-Confined MCP Server**: Full scriptable CLI (`lorecraft-cli`) and sandboxed stdio MCP server requiring `--automation-read-root` and `--automation-write-root`.

## Build & Verify

```powershell
cargo run -p xtask -- icon
cargo run -p xtask -- check
cargo run -p lorecraft
```
