//! Dataset directory aggregation for hundred/thousand-file asset batches.

use std::collections::BTreeMap;

use craft_preview::is_image_path;
use lorecraft_backend::{ChangeAction, StatusEntry};

/// Summary of all working-tree changes grouped under a single directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderGroup {
    /// Directory path (`"."` for repository root).
    pub dir: String,
    pub total_files: usize,
    pub staged_files: usize,
    pub added: usize,
    pub modified: usize,
    pub deleted: usize,
    pub image_files: usize,
    pub total_bytes: u64,
    pub entries: Vec<StatusEntry>,
}

/// Groups a flat list of [`StatusEntry`] items by parent directory.
#[must_use]
pub fn group_entries_by_folder(entries: &[StatusEntry]) -> Vec<FolderGroup> {
    let mut map: BTreeMap<String, Vec<StatusEntry>> = BTreeMap::new();
    for entry in entries {
        let dir = parent_dir(&entry.path).to_owned();
        map.entry(dir).or_default().push(entry.clone());
    }

    map.into_iter()
        .map(|(dir, group_entries)| {
            let mut staged_files = 0usize;
            let mut added = 0usize;
            let mut modified = 0usize;
            let mut deleted = 0usize;
            let mut image_files = 0usize;
            let mut total_bytes = 0u64;

            for e in &group_entries {
                if e.staged {
                    staged_files += 1;
                }
                match e.action {
                    ChangeAction::Add | ChangeAction::Copy => added += 1,
                    ChangeAction::Modify | ChangeAction::Move => modified += 1,
                    ChangeAction::Delete => deleted += 1,
                    ChangeAction::Keep | ChangeAction::Unknown => {}
                }
                if is_image_path(&e.path) {
                    image_files += 1;
                }
                total_bytes = total_bytes.saturating_add(e.size);
            }

            FolderGroup {
                dir,
                total_files: group_entries.len(),
                staged_files,
                added,
                modified,
                deleted,
                image_files,
                total_bytes,
                entries: group_entries,
            }
        })
        .collect()
}

/// Extracts POSIX parent directory or `"."` for root-level files.
#[must_use]
pub fn parent_dir(repo_path: &str) -> &str {
    match repo_path.rsplit_once('/') {
        Some((parent, _)) if !parent.is_empty() => parent,
        _ => ".",
    }
}
