# Rules for agents in LoreCraft

LoreCraft follows the ArtCraft clean-room engineering standards (`storytold/craft-contrib`).

## This repository

LoreCraft is an open-source, clean-room local desktop visual client for Epic Games' open-source Lore VCS, built in pure Rust for the ArtCraft ecosystem.

- **Layout**:
  - `crates/lore-backend` — `LoreBackend` trait + `CliJsonBackend` driving `lore --json` NDJSON streams
  - `crates/preview` — Pure-Rust text diff, 4-mode image visual diff (PSNR/SSIM/heatmap), CSV diff, and dataset folder aggregation
  - `crates/engine` — Headless repository state machine, command dispatcher, DAG layout, `.loreignore` templates, and `notify -> lore dirty` watcher
  - `crates/mcp` — Path-confined stdio MCP server (`craft-mcp-server`)
  - `crates/ui-egui` — ArtCraft-aligned dual-theme (Light & Dark) native `egui` workbench built on `craft-ui` and `craft-theme`
  - `apps/lorecraft` — Desktop GUI entrypoint with pure-Rust `.ico` resource embedder
  - `apps/lorecraft-cli` — Headless CLI and path-confined MCP server entrypoint
  - `xtask` — Quality gates (`check`, `audit`, `icon`)
- **Commands**:
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
  - `cargo run -p xtask -- check`
- **Hard rules**:
  - `unsafe_code = "forbid"` across the entire workspace.
  - Non-test code MUST NOT use `unwrap()`, `expect()`, `panic!`, `todo!`, `unimplemented!`, or `unreachable!`.
  - Clean room: MUST NOT read, copy, or reference GPL/LGPL/AGPL VCS clients or proprietary app assets.
  - UI colours, sizes, and typography MUST come from `craft-theme` / `craft-ui` semantic tokens.
  - Panels MUST mutate engine state through registered headless engine commands.
  - `lorecraft-cli mcp` MUST refuse to start without `--automation-read-root` and `--automation-write-root` and MUST reject any path outside them.
