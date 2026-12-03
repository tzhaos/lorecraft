//! Domain data models for Epic Games' Lore VCS.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub(crate) const ZERO_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Health and installation probe of local Lore binaries.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoreEnvStatus {
    /// Resolved path to the `lore` executable, if found.
    pub lore_path: Option<PathBuf>,
    /// Raw version string returned by `lore --version`.
    pub lore_version: Option<String>,
    /// Resolved path to `loreserver`, if installed alongside `lore`.
    pub loreserver_path: Option<PathBuf>,
}

impl LoreEnvStatus {
    /// Returns `true` when a usable `lore` CLI binary was discovered.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.lore_path.is_some()
    }
}

/// File change action reported by `lore status` or `lore revision info --delta`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChangeAction {
    Add,
    Modify,
    Delete,
    Move,
    Copy,
    Keep,
    Unknown,
}

impl ChangeAction {
    /// Parses a Lore JSON action tag.
    #[must_use]
    pub fn from_lore_str(raw: &str) -> Self {
        match raw.to_ascii_lowercase().as_str() {
            "add" | "added" => Self::Add,
            "modify" | "modified" => Self::Modify,
            "delete" | "deleted" => Self::Delete,
            "move" | "moved" | "rename" => Self::Move,
            "copy" | "copied" => Self::Copy,
            "keep" => Self::Keep,
            _ => Self::Unknown,
        }
    }

    /// Single-character badge label (`A`, `M`, `D`, `R`, `C`, `!`, `?`).
    #[must_use]
    pub const fn badge(self) -> &'static str {
        match self {
            Self::Add => "A",
            Self::Modify => "M",
            Self::Delete => "D",
            Self::Move => "R",
            Self::Copy => "C",
            Self::Keep => "!",
            Self::Unknown => "?",
        }
    }
}

/// A working-tree file entry returned by `lore status`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusEntry {
    pub path: String,
    pub from_path: Option<String>,
    pub size: u64,
    pub action: ChangeAction,
    pub is_dir: bool,
    pub staged: bool,
    pub dirty: bool,
    pub conflict: bool,
    pub conflict_unresolved: bool,
}

/// High-level repository revision & branch state reported by `lore status`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoHeadState {
    pub repository_id: String,
    pub branch_id: String,
    pub branch_name: String,
    pub revision: String,
    pub revision_number: u64,
    /// Non-zero revision hash being merged into the active branch during a merge conflict.
    pub revision_merged: String,
    pub remote_available: bool,
    pub is_local_ahead: u64,
    pub is_remote_ahead: u64,
}

impl RepoHeadState {
    /// Returns `true` when an in-progress merge session is active.
    #[must_use]
    pub fn is_merging(&self) -> bool {
        !self.revision_merged.is_empty() && self.revision_merged != ZERO_HASH
    }
}

/// Complete snapshot returned by `status()`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusSnapshot {
    pub head: RepoHeadState,
    pub entries: Vec<StatusEntry>,
}

/// Streaming progress update emitted during commits or large transfers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferProgress {
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_transferred: u64,
    pub bytes_total: u64,
    pub stage_label: String,
}

/// Metadata value stored on a Lore revision, branch, or file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetadataEntry {
    pub key: String,
    pub value: String,
    pub kind: String,
}

/// A single revision returned by `lore history`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionSummary {
    pub revision: String,
    pub revision_number: u64,
    pub parents: Vec<String>,
    pub message: String,
    pub author: String,
    pub timestamp_ms: Option<i64>,
    pub branch_id: String,
    pub custom_metadata: BTreeMap<String, String>,
}

impl RevisionSummary {
    /// Short 8-character hash prefix for compact display.
    #[must_use]
    pub fn short_hash(&self) -> &str {
        self.revision.get(..8).unwrap_or(&self.revision)
    }

    /// First line of the commit message.
    #[must_use]
    pub fn summary_line(&self) -> &str {
        self.message.lines().next().unwrap_or("")
    }
}

/// Detailed file delta item returned by `lore revision info --delta`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionDeltaEntry {
    pub path: String,
    pub from_path: Option<String>,
    pub size: u64,
    pub action: ChangeAction,
    pub is_file: bool,
}

/// Detailed revision inspection returned by `lore revision info --delta`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionDetail {
    pub summary: RevisionSummary,
    pub deltas: Vec<RevisionDeltaEntry>,
}

/// Detailed Lore file metadata returned by `lore file info` + `lore file dependency list`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDetailInfo {
    pub path: String,
    pub hash: String,
    pub local_hash: String,
    pub context: String,
    pub repo_size: u64,
    pub local_size: u64,
    pub dependencies: Vec<String>,
}

/// Single entry returned by `lore file history`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileHistoryEntry {
    pub path: String,
    pub revision: String,
    pub revision_number: u64,
    pub action: ChangeAction,
    pub size: u64,
    pub author: String,
    pub message: String,
    pub timestamp_ms: Option<i64>,
}

/// Branch record returned by `lore branch list`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchInfo {
    pub id: String,
    pub name: String,
    pub latest_revision: String,
    pub creator: String,
    pub created_ms: Option<i64>,
    pub is_current: bool,
    pub archived: bool,
}

/// Strategy for resolving a conflicted file during `lore branch merge`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictResolution {
    Mine,
    Theirs,
    WorkingCopy,
}

/// Outcome of `lore branch merge`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeOutcome {
    pub has_conflicts: bool,
    pub conflict_files: Vec<String>,
}

/// Result of a commit operation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitResult {
    pub revision: String,
    pub revision_number: u64,
    pub files_committed: u64,
    pub bytes_committed: u64,
}

/// Result of repository verification (`lore repository verify`) or GC (`lore repository gc`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaintenanceReport {
    pub operation: String,
    pub succeeded: bool,
    pub summary: String,
    pub log_lines: Vec<String>,
}

/// Disk-space and FastCDC deduplication statistics for the local `.lore/` store.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageStats {
    pub working_tree_bytes: u64,
    pub working_file_count: u64,
    pub lore_store_bytes: u64,
    pub store_object_count: u64,
    pub revision_count: u64,
    /// Estimated total logical bytes across revisions (`working_tree_bytes * revision_count.max(1)`).
    pub estimated_logical_bytes: u64,
    /// Estimated deduplication savings in bytes.
    pub saved_bytes: u64,
}

/// A rule inside `.lore/view` sparse checkout configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SparseViewRule {
    pub include: bool,
    pub pattern: String,
}

/// Lock record returned by `lore lock query`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileLockEntry {
    pub path: String,
    pub owner: String,
    pub branch: String,
}

/// Sub-repository link record returned by `lore link list`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoLinkEntry {
    pub mount_path: String,
    pub target: String,
    pub pinned_revision: String,
}

/// Local overlay layer record returned by `lore layer list`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoLayerEntry {
    pub mount_path: String,
    pub target: String,
}

/// Shared store & parallel workspace instance snapshot (`R02`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTopology {
    pub shared_store_path: Option<String>,
    pub shared_store_note: String,
    pub instances: Vec<InstanceEntry>,
}

/// A parallel Lore working-tree instance sharing a store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceEntry {
    pub id: String,
    pub path: String,
    pub branch: String,
    pub is_current: bool,
}

/// Runtime status of the managed local `loreserver` process (`R01`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalServerStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub address: String,
    pub data_dir: PathBuf,
    pub last_message: String,
}

/// Request options for creating a new local offline Lore repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreateRepoRequest {
    pub target_dir: PathBuf,
    pub repo_name: String,
    pub identity: String,
    pub loreignore_content: Option<String>,
}
