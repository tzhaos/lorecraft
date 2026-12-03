# LoreCraft Roadmap

## Phase 1 (Current MVP)
- `LoreBackend` trait + `CliJsonBackend` (`lore --json` NDJSON event/progress parser with offline trailing-111 handling)
- Onboarding Welcome Hub, `lore.exe` environment self-check, and Local Offline Repo Create Wizard (`.loreignore` presets + identity)
- Dual-theme (`Light` & `Dark`) 3-pane desktop workbench (`craft-ui` + `craft-theme` + `craft-theme-store`)
- Automatic `notify -> lore dirty` file watcher + on-demand `Full Scan`
- Intent staging checkboxes, Commit Composer with structured Metadata KV + `lore revision amend`
- Side-by-side / Unified text diff, 4-mode Image Visual Diff (Side-by-Side / Swipe / Onion Skin / Pixel Diff + PSNR & SSIM), Dataset folder summary + thumbnail grid, CSV table diff, Binary inspector
- Branch switcher (list / create / switch / merge)
- History timeline with 2-lane visual DAG branch graph, metadata search, and single-file restore (`lore file write`)
- Headless CLI + path-confined `lorecraft-cli mcp`

## Phase 2
- Visual binary/image merge conflict resolver (`Mine` vs `Theirs`)
- Storage dedup, BLAKE3 `repository verify`, and `repository gc` drawer
- Editable `.loreignore` inspector

## Phase 3
- Managed local `loreserver` daemon (`127.0.0.1`)
- Shared Store parallel instances (worktrees) and visual `.lore/view` sparse tree picker
- File locks (`lore lock`), Sub-Repo Links & Local Layers
