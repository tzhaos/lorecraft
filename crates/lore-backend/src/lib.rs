//! Lore VCS backend trait, streaming NDJSON CLI driver, and local `loreserver` controller.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod cli;
pub mod ndjson;
pub mod server;
pub mod types;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use thiserror::Error;

pub use crate::cli::CliJsonBackend;
pub use crate::server::LocalServerManager;
pub use crate::types::{
    BranchInfo, ChangeAction, CommitResult, ConflictResolution, CreateRepoRequest, FileDetailInfo, FileHistoryEntry, FileLockEntry, InstanceEntry,
    LocalServerStatus, LoreEnvStatus, MaintenanceReport, MergeOutcome, MetadataEntry, RepoHeadState, RepoLayerEntry, RepoLinkEntry,
    RevisionDeltaEntry, RevisionDetail, RevisionSummary, SparseViewRule, StatusEntry, StatusSnapshot, StorageStats, TransferProgress,
    WorkspaceTopology,
};

/// Errors produced by a [`LoreBackend`] implementation.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum BackendError {
    #[error("Lore CLI (`lore`) was not found on PATH or in user bin directories")]
    LoreNotFound,
    #[error("failed to spawn `{program}`: {reason}")]
    SpawnFailed { program: String, reason: String },
    #[error("Lore command failed: {0}")]
    CommandFailed(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("I/O error: {0}")]
    Io(String),
}

/// Abstract Lore repository operations so GUI/CLI/MCP remain decoupled from CLI vs direct SDK transport.
pub trait LoreBackend: Send + Sync {
    fn probe_environment(&self) -> LoreEnvStatus;
    fn create_offline_repo(&self, req: &CreateRepoRequest) -> Result<PathBuf, BackendError>;
    fn status(&self, repo_dir: &Path, full_scan: bool) -> Result<StatusSnapshot, BackendError>;
    fn mark_dirty(&self, repo_dir: &Path, paths: &[String]) -> Result<(), BackendError>;
    fn stage(&self, repo_dir: &Path, paths: &[String]) -> Result<(), BackendError>;
    fn unstage(&self, repo_dir: &Path, paths: &[String]) -> Result<(), BackendError>;
    fn reset_files(&self, repo_dir: &Path, paths: &[String], purge_untracked: bool) -> Result<(), BackendError>;
    fn commit(
        &self,
        repo_dir: &Path,
        message: &str,
        metadata: &BTreeMap<String, String>,
        amend: bool,
        on_progress: Option<&mut dyn FnMut(TransferProgress)>,
    ) -> Result<CommitResult, BackendError>;
    fn history(&self, repo_dir: &Path, limit: Option<usize>) -> Result<Vec<RevisionSummary>, BackendError>;
    fn revision_info(&self, repo_dir: &Path, revision_spec: &str) -> Result<RevisionDetail, BackendError>;
    fn revision_revert(&self, repo_dir: &Path, revision_spec: &str) -> Result<(), BackendError>;
    fn revision_cherry_pick(&self, repo_dir: &Path, revision_spec: &str) -> Result<(), BackendError>;
    fn file_info(&self, repo_dir: &Path, repo_path: &str) -> Result<FileDetailInfo, BackendError>;
    fn file_history(&self, repo_dir: &Path, repo_path: &str) -> Result<Vec<FileHistoryEntry>, BackendError>;
    fn branches(&self, repo_dir: &Path) -> Result<Vec<BranchInfo>, BackendError>;
    fn branch_create(&self, repo_dir: &Path, name: &str) -> Result<(), BackendError>;
    fn branch_switch(&self, repo_dir: &Path, name: &str) -> Result<(), BackendError>;
    fn branch_merge(&self, repo_dir: &Path, source_branch: &str, message: Option<&str>) -> Result<MergeOutcome, BackendError>;
    fn resolve_conflict(&self, repo_dir: &Path, repo_path: &str, resolution: ConflictResolution) -> Result<(), BackendError>;
    fn merge_abort(&self, repo_dir: &Path) -> Result<(), BackendError>;
    fn extract_file(&self, repo_dir: &Path, repo_path: &str, revision_spec: &str, output_file: &Path) -> Result<(), BackendError>;
    fn verify(&self, repo_dir: &Path) -> Result<MaintenanceReport, BackendError>;
    fn gc(&self, repo_dir: &Path) -> Result<MaintenanceReport, BackendError>;
    fn storage_stats(&self, repo_dir: &Path, revision_count: u64) -> Result<StorageStats, BackendError>;
    fn read_loreignore(&self, repo_dir: &Path) -> Result<String, BackendError>;
    fn write_loreignore(&self, repo_dir: &Path, content: &str) -> Result<(), BackendError>;
    fn read_sparse_view(&self, repo_dir: &Path) -> Result<Vec<SparseViewRule>, BackendError>;
    fn write_sparse_view(&self, repo_dir: &Path, rules: &[SparseViewRule]) -> Result<(), BackendError>;
    fn list_locks(&self, repo_dir: &Path) -> Result<Vec<FileLockEntry>, BackendError>;
    fn lock_acquire(&self, repo_dir: &Path, paths: &[String]) -> Result<(), BackendError>;
    fn lock_release(&self, repo_dir: &Path, paths: &[String]) -> Result<(), BackendError>;
    fn list_links(&self, repo_dir: &Path) -> Result<Vec<RepoLinkEntry>, BackendError>;
    fn list_layers(&self, repo_dir: &Path) -> Result<Vec<RepoLayerEntry>, BackendError>;
    fn workspace_topology(&self, repo_dir: &Path) -> Result<WorkspaceTopology, BackendError>;
}

/// Checks whether a directory (or any ancestor) contains a `.lore` repository marker directory.
#[must_use]
pub fn find_lore_repo_root(start: &Path) -> Option<PathBuf> {
    let mut cur = if start.is_file() { start.parent()?.to_path_buf() } else { start.to_path_buf() };
    loop {
        if cur.join(".lore").is_dir() {
            return Some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn offline_repo_end_to_end_lifecycle_with_live_lore_cli() {
        let backend = CliJsonBackend::new(None, Some("tester@lorecraft".to_owned()));
        let env = backend.probe_environment();
        if !env.is_ready() {
            return;
        }

        let tmp = tempfile::tempdir().expect("tempdir");
        let repo_dir = tmp.path().join("dataset-repo");
        backend
            .create_offline_repo(&CreateRepoRequest {
                target_dir: repo_dir.clone(),
                repo_name: "dataset-repo".to_owned(),
                identity: "tester@lorecraft".to_owned(),
                loreignore_content: Some("*.tmp\n__pycache__/\n".to_owned()),
            })
            .expect("create offline repo");

        assert_eq!(find_lore_repo_root(&repo_dir), Some(repo_dir.clone()));

        std::fs::write(repo_dir.join("notes.txt"), "hello v1\nline 2\n").expect("write notes");
        let st = backend.status(&repo_dir, true).expect("status scan");
        assert!(st.entries.iter().any(|e| e.path == "notes.txt" && !e.staged));

        backend.stage(&repo_dir, &["notes.txt".to_owned(), ".loreignore".to_owned()]).expect("stage");
        let mut meta = BTreeMap::new();
        meta.insert("psnr".to_owned(), "34.2dB".to_owned());
        meta.insert("split".to_owned(), "train".to_owned());

        let commit_res = backend.commit(&repo_dir, "Initial snapshot", &meta, false, None).expect("commit");
        assert_eq!(commit_res.revision_number, 1);

        let history = backend.history(&repo_dir, Some(10)).expect("history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].message, "Initial snapshot");
        assert_eq!(history[0].custom_metadata.get("psnr").map(String::as_str), Some("34.2dB"));

        let finfo = backend.file_info(&repo_dir, "notes.txt").expect("file info");
        assert!(!finfo.hash.is_empty());

        let fhist = backend.file_history(&repo_dir, "notes.txt").expect("file history");
        assert_eq!(fhist.len(), 1);

        // Two-branch merge conflict & resolution (`D06`)
        backend.branch_create(&repo_dir, "exp-clahe").expect("branch create");
        backend.branch_switch(&repo_dir, "exp-clahe").expect("switch exp-clahe");
        std::fs::write(repo_dir.join("notes.txt"), "exp clahe branch\n").expect("write exp");
        backend.status(&repo_dir, true).expect("scan exp");
        backend.stage(&repo_dir, &["notes.txt".to_owned()]).expect("stage exp");
        backend.commit(&repo_dir, "Exp edit", &BTreeMap::new(), false, None).expect("commit exp");

        backend.branch_switch(&repo_dir, "main").expect("switch main");
        std::fs::write(repo_dir.join("notes.txt"), "main branch edit\n").expect("write main");
        backend.status(&repo_dir, true).expect("scan main");
        backend.stage(&repo_dir, &["notes.txt".to_owned()]).expect("stage main");
        backend.commit(&repo_dir, "Main edit", &BTreeMap::new(), false, None).expect("commit main");

        let merge = backend.branch_merge(&repo_dir, "exp-clahe", None).expect("merge with conflict");
        assert!(merge.has_conflicts);
        assert!(merge.conflict_files.iter().any(|f| f == "notes.txt"));

        let st_merge = backend.status(&repo_dir, false).expect("status during merge");
        assert!(st_merge.head.is_merging());

        backend.resolve_conflict(&repo_dir, "notes.txt", ConflictResolution::Theirs).expect("resolve theirs");
        backend.commit(&repo_dir, "Merge exp-clahe", &BTreeMap::new(), false, None).expect("commit merge");
        assert_eq!(std::fs::read_to_string(repo_dir.join("notes.txt")).expect("read resolved"), "exp clahe branch\n");

        // Sparse view & storage stats
        let rules = vec![SparseViewRule { include: true, pattern: "notes.txt".to_owned() }];
        backend.write_sparse_view(&repo_dir, &rules).expect("write sparse view");
        assert_eq!(backend.read_sparse_view(&repo_dir).expect("read sparse view"), rules);

        let stats = backend.storage_stats(&repo_dir, 3).expect("storage stats");
        assert!(stats.lore_store_bytes > 0);

        let verify = backend.verify(&repo_dir).expect("verify");
        assert!(verify.succeeded);
    }
}
