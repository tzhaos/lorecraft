//! Debounced filesystem watcher bridging OS file events to `lore dirty`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// Watches a Lore working tree (ignoring `.lore/` internals) and collects modified relative paths.
pub struct RepoWatcher {
    repo_root: PathBuf,
    _watcher: RecommendedWatcher,
    rx: Receiver<notify::Result<Event>>,
}

impl RepoWatcher {
    /// Starts recursive filesystem watching on `repo_root`.
    pub fn start(repo_root: &Path) -> Result<Self, String> {
        let canonical = std::fs::canonicalize(repo_root).unwrap_or_else(|_| repo_root.to_path_buf());
        let (tx, rx) = mpsc::channel();
        let mut watcher = notify::recommended_watcher(move |res| {
            let _ = tx.send(res);
        })
        .map_err(|err| format!("failed to create file watcher: {err}"))?;

        watcher.watch(&canonical, RecursiveMode::Recursive).map_err(|err| format!("failed to watch `{}`: {err}", canonical.display()))?;

        Ok(Self { repo_root: canonical, _watcher: watcher, rx })
    }

    /// Drains all pending filesystem events and returns deduplicated repo-relative POSIX paths.
    pub fn drain_dirty_paths(&self) -> Vec<String> {
        let mut dirty = BTreeSet::new();
        while let Ok(event_res) = self.rx.try_recv() {
            let Ok(event) = event_res else {
                continue;
            };
            if matches!(event.kind, EventKind::Access(_)) {
                continue;
            }
            for path in event.paths {
                if let Some(rel) = to_repo_relative_posix(&self.repo_root, &path)
                    && !is_internal_lore_path(&rel)
                {
                    dirty.insert(rel);
                }
            }
        }
        dirty.into_iter().collect()
    }
}

fn to_repo_relative_posix(repo_root: &Path, abs_path: &Path) -> Option<String> {
    let rel = abs_path.strip_prefix(repo_root).ok()?;
    let mut parts = Vec::new();
    for comp in rel.components() {
        let s = comp.as_os_str().to_string_lossy();
        if !s.is_empty() {
            parts.push(s.into_owned());
        }
    }
    if parts.is_empty() { None } else { Some(parts.join("/")) }
}

fn is_internal_lore_path(rel_posix: &str) -> bool {
    rel_posix == ".lore" || rel_posix.starts_with(".lore/") || rel_posix.starts_with(".git/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_internal_lore_metadata_directory() {
        assert!(is_internal_lore_path(".lore"));
        assert!(is_internal_lore_path(".lore/store/chunks/abc"));
        assert!(!is_internal_lore_path(".loreignore"));
        assert!(!is_internal_lore_path("raw_images/img001.png"));
    }
}
