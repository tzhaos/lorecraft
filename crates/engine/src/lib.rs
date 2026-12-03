//! Headless LoreCraft engine coordinating repository state, commands, previews, DAG layout,
//! storage/sparse/locks/links management, and local `loreserver` lifecycle.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod dag;
pub mod templates;
pub mod watcher;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lorecraft_backend::{
    BackendError, BranchInfo, ChangeAction, CliJsonBackend, CommitResult, ConflictResolution, CreateRepoRequest, FileHistoryEntry, FileLockEntry,
    LocalServerManager, LocalServerStatus, LoreBackend, LoreEnvStatus, MaintenanceReport, MergeOutcome, RepoHeadState, RepoLayerEntry, RepoLinkEntry,
    RevisionDetail, RevisionSummary, SparseViewRule, StatusEntry, StorageStats, WorkspaceTopology, find_lore_repo_root,
};
use lorecraft_preview::{FolderGroup, PreviewPayload, group_entries_by_folder, inspect_file_pair, is_image_path, load_thumbnail_bitmap};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use crate::dag::{DagRowLayout, compute_dag_layout};
pub use crate::templates::IgnorePreset;
pub use crate::watcher::RepoWatcher;

/// Engine-level errors surfaced cleanly to GUI, CLI, and MCP callers.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum EngineError {
    #[error("no repository is currently open")]
    NoActiveRepo,
    #[error("directory `{0}` is not inside a Lore repository (`.lore/` not found)")]
    NotALoreRepo(PathBuf),
    #[error("{0}")]
    Backend(#[from] BackendError),
    #[error("I/O error: {0}")]
    Io(String),
}

/// Active sidebar mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarTab {
    #[default]
    Changes,
    History,
}

/// Top-level workspace view switcher covering every panel in the FigCraft design.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkspaceSurface {
    /// Core 3-pane Changes / History / Diff / Conflict workbench (`D01..D06`, `L01..L04`).
    #[default]
    Workbench,
    /// Storage Dedup, BLAKE3 Verify, GC, `.loreignore` editor & local `loreserver` (`R01`).
    StorageAndServer,
    /// Shared Store Parallel Workspaces & Visual `.lore/view` Sparse Tree Picker (`R02`).
    WorkspacesAndSparse,
    /// Team File Locks, Sub-Repo Links / Layers & Confined MCP Agent Console (`R03`).
    LocksLinksMcp,
    /// Full 6-section Application Settings Workbench (`P04`).
    Settings,
}

/// Selection target in the workspace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ActiveSelection {
    #[default]
    None,
    WorkingFile(String),
    WorkingFolder(String),
    HistoryRevision {
        revision: String,
        file_path: Option<String>,
    },
}

/// Registered headless commands (every GUI panel and MCP tool mutates engine state through this enum).
#[derive(Clone, Debug)]
pub enum EngineCommand {
    ProbeEnvironment,
    CreateOfflineRepo { target_dir: PathBuf, repo_name: String, identity: String, preset: IgnorePreset },
    OpenRepo(PathBuf),
    CloseRepo,
    RefreshStatus { full_scan: bool },
    MarkDirty(Vec<String>),
    StageFiles(Vec<String>),
    UnstageFiles(Vec<String>),
    ResetFiles { paths: Vec<String>, purge_untracked: bool },
    Commit { message: String, metadata: BTreeMap<String, String>, amend: bool },
    RefreshHistory { limit: Option<usize> },
    InspectRevision(String),
    RevertRevision(String),
    CherryPickRevision(String),
    LoadFileHistory(String),
    RefreshBranches,
    CreateBranch(String),
    SwitchBranch(String),
    MergeBranch { source: String, message: Option<String> },
    ResolveConflict { path: String, resolution: ConflictResolution },
    AbortMerge,
    SelectWorkingFile(String),
    ForceTextPreview(String),
    SelectWorkingFolder(String),
    SelectHistoryFile { revision: String, file_path: String },
    RestoreFileFromRevision { revision: String, file_path: String },
    RunVerify,
    RunGc,
    RefreshStorageAndIgnore,
    SaveLoreIgnore(String),
    RefreshTopologyAndSparse,
    SaveSparseView(Vec<SparseViewRule>),
    RefreshLocksAndLinks,
    AcquireLock(String),
    ReleaseLock(String),
    StartLocalServer { data_dir: PathBuf },
    StopLocalServer,
    PollLocalServer,
}

/// Outcome returned by [`LoreEngine::execute`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EngineOutcome {
    pub summary: String,
    pub commit_result: Option<CommitResult>,
    pub merge_outcome: Option<MergeOutcome>,
    pub maintenance: Option<MaintenanceReport>,
}

impl EngineOutcome {
    fn ok(summary: impl Into<String>) -> Self {
        Self { summary: summary.into(), commit_result: None, merge_outcome: None, maintenance: None }
    }
}

/// Headless LoreCraft repository state container.
pub struct LoreEngine {
    backend: Arc<dyn LoreBackend>,
    server_mgr: LocalServerManager,
    pub env_status: LoreEnvStatus,
    pub repo_dir: Option<PathBuf>,
    pub head: RepoHeadState,
    pub status_entries: Vec<StatusEntry>,
    pub folder_groups: Vec<FolderGroup>,
    pub branches: Vec<BranchInfo>,
    pub history: Vec<RevisionSummary>,
    pub dag_layout: Vec<DagRowLayout>,
    pub active_revision_detail: Option<RevisionDetail>,
    pub file_history_modal: Option<(String, Vec<FileHistoryEntry>)>,
    pub selection: ActiveSelection,
    pub preview: PreviewPayload,
    pub last_maintenance: Option<MaintenanceReport>,
    pub storage_stats: StorageStats,
    pub loreignore_text: String,
    pub sparse_rules: Vec<SparseViewRule>,
    pub repo_subdirectories: Vec<String>,
    pub topology: WorkspaceTopology,
    pub locks: Vec<FileLockEntry>,
    pub links: Vec<RepoLinkEntry>,
    pub layers: Vec<RepoLayerEntry>,
    pub local_server_status: LocalServerStatus,
}

impl Default for LoreEngine {
    fn default() -> Self {
        Self::new(Arc::new(CliJsonBackend::default()))
    }
}

impl LoreEngine {
    /// Creates a new headless engine backed by `backend`.
    #[must_use]
    pub fn new(backend: Arc<dyn LoreBackend>) -> Self {
        let env_status = backend.probe_environment();
        let mut server_mgr = LocalServerManager::default();
        let local_server_status = server_mgr.status();
        Self {
            backend,
            server_mgr,
            env_status,
            repo_dir: None,
            head: RepoHeadState::default(),
            status_entries: Vec::new(),
            folder_groups: Vec::new(),
            branches: Vec::new(),
            history: Vec::new(),
            dag_layout: Vec::new(),
            active_revision_detail: None,
            file_history_modal: None,
            selection: ActiveSelection::None,
            preview: PreviewPayload::Empty,
            last_maintenance: None,
            storage_stats: StorageStats::default(),
            loreignore_text: String::new(),
            sparse_rules: Vec::new(),
            repo_subdirectories: Vec::new(),
            topology: WorkspaceTopology::default(),
            locks: Vec::new(),
            links: Vec::new(),
            layers: Vec::new(),
            local_server_status,
        }
    }

    /// Returns a clone of the underlying backend handle (for background streaming workers).
    #[must_use]
    pub fn backend(&self) -> Arc<dyn LoreBackend> {
        Arc::clone(&self.backend)
    }

    /// Replaces the backend implementation (e.g. after changing configured `lore.exe` path or identity).
    pub fn set_backend(&mut self, backend: Arc<dyn LoreBackend>) {
        self.env_status = backend.probe_environment();
        self.backend = backend;
    }

    /// Returns the number of currently staged files.
    #[must_use]
    pub fn staged_count(&self) -> usize {
        self.status_entries.iter().filter(|e| e.staged).count()
    }

    /// Returns the number of unresolved merge conflict files.
    #[must_use]
    pub fn unresolved_conflict_count(&self) -> usize {
        self.status_entries.iter().filter(|e| e.conflict_unresolved).count()
    }

    /// Returns the display name of the open repository directory.
    #[must_use]
    pub fn repo_name(&self) -> Option<String> {
        self.repo_dir.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned())
    }

    /// Executes a registered [`EngineCommand`] synchronously and updates headless state.
    pub fn execute(&mut self, cmd: EngineCommand) -> Result<EngineOutcome, EngineError> {
        match cmd {
            EngineCommand::ProbeEnvironment => {
                self.env_status = self.backend.probe_environment();
                Ok(EngineOutcome::ok(self.env_status.lore_version.clone().unwrap_or_else(|| "Lore CLI not detected".to_owned())))
            }
            EngineCommand::CreateOfflineRepo { target_dir, repo_name, identity, preset } => {
                let created = self.backend.create_offline_repo(&CreateRepoRequest {
                    target_dir,
                    repo_name: repo_name.clone(),
                    identity,
                    loreignore_content: preset.content().map(str::to_owned),
                })?;
                self.open_repo_internal(created)?;
                Ok(EngineOutcome::ok(format!("Created local Lore repository `{repo_name}`")))
            }
            EngineCommand::OpenRepo(path) => {
                let root = find_lore_repo_root(&path).ok_or(EngineError::NotALoreRepo(path))?;
                self.open_repo_internal(root.clone())?;
                Ok(EngineOutcome::ok(format!("Opened repository `{}`", root.display())))
            }
            EngineCommand::CloseRepo => {
                self.reset_repo_state();
                Ok(EngineOutcome::ok("Closed repository"))
            }
            EngineCommand::RefreshStatus { full_scan } => {
                let repo = self.require_repo()?;
                self.refresh_status_internal(&repo, full_scan)?;
                Ok(EngineOutcome::ok(format!("Found {} changed file(s)", self.status_entries.len())))
            }
            EngineCommand::MarkDirty(paths) => {
                let repo = self.require_repo()?;
                self.backend.mark_dirty(&repo, &paths)?;
                self.refresh_status_internal(&repo, false)?;
                Ok(EngineOutcome::ok(format!("Marked {} path(s) dirty", paths.len())))
            }
            EngineCommand::StageFiles(paths) => {
                let repo = self.require_repo()?;
                self.backend.stage(&repo, &paths)?;
                self.refresh_status_internal(&repo, false)?;
                Ok(EngineOutcome::ok(format!("Staged {} path(s)", paths.len())))
            }
            EngineCommand::UnstageFiles(paths) => {
                let repo = self.require_repo()?;
                self.backend.unstage(&repo, &paths)?;
                self.refresh_status_internal(&repo, false)?;
                Ok(EngineOutcome::ok(format!("Unstaged {} path(s)", paths.len())))
            }
            EngineCommand::ResetFiles { paths, purge_untracked } => {
                let repo = self.require_repo()?;
                self.backend.reset_files(&repo, &paths, purge_untracked)?;
                self.refresh_status_internal(&repo, true)?;
                Ok(EngineOutcome::ok(format!("Reset {} path(s)", paths.len())))
            }
            EngineCommand::Commit { message, metadata, amend } => {
                let repo = self.require_repo()?;
                let res = self.backend.commit(&repo, &message, &metadata, amend, None)?;
                self.refresh_status_internal(&repo, false)?;
                let _ = self.refresh_history_internal(&repo, Some(100));
                let _ = self.refresh_branches_internal(&repo);
                Ok(EngineOutcome {
                    summary: format!("Committed revision #{}", res.revision_number),
                    commit_result: Some(res),
                    merge_outcome: None,
                    maintenance: None,
                })
            }
            EngineCommand::RefreshHistory { limit } => {
                let repo = self.require_repo()?;
                self.refresh_history_internal(&repo, limit)?;
                Ok(EngineOutcome::ok(format!("Loaded {} revision(s)", self.history.len())))
            }
            EngineCommand::InspectRevision(rev) => {
                let repo = self.require_repo()?;
                let detail = self.backend.revision_info(&repo, &rev)?;
                let first_file = detail.deltas.first().map(|d| d.path.clone());
                self.active_revision_detail = Some(detail);
                self.selection = ActiveSelection::HistoryRevision { revision: rev.clone(), file_path: first_file.clone() };
                if let Some(fp) = first_file {
                    self.load_history_file_preview(&repo, &rev, &fp);
                } else {
                    self.preview = PreviewPayload::Empty;
                }
                Ok(EngineOutcome::ok(format!("Inspected revision `{rev}`")))
            }
            EngineCommand::RevertRevision(rev) => {
                let repo = self.require_repo()?;
                self.backend.revision_revert(&repo, &rev)?;
                self.refresh_status_internal(&repo, true)?;
                let _ = self.refresh_history_internal(&repo, Some(100));
                Ok(EngineOutcome::ok(format!("Reverted revision `{rev}`")))
            }
            EngineCommand::CherryPickRevision(rev) => {
                let repo = self.require_repo()?;
                self.backend.revision_cherry_pick(&repo, &rev)?;
                self.refresh_status_internal(&repo, true)?;
                let _ = self.refresh_history_internal(&repo, Some(100));
                Ok(EngineOutcome::ok(format!("Cherry-picked revision `{rev}`")))
            }
            EngineCommand::LoadFileHistory(path) => {
                let repo = self.require_repo()?;
                let entries = self.backend.file_history(&repo, &path)?;
                let count = entries.len();
                self.file_history_modal = Some((path.clone(), entries));
                Ok(EngineOutcome::ok(format!("Loaded {count} revision(s) for `{path}`")))
            }
            EngineCommand::RefreshBranches => {
                let repo = self.require_repo()?;
                self.refresh_branches_internal(&repo)?;
                Ok(EngineOutcome::ok(format!("Loaded {} branch(es)", self.branches.len())))
            }
            EngineCommand::CreateBranch(name) => {
                let repo = self.require_repo()?;
                self.backend.branch_create(&repo, &name)?;
                self.refresh_branches_internal(&repo)?;
                self.refresh_status_internal(&repo, false)?;
                Ok(EngineOutcome::ok(format!("Created branch `{name}`")))
            }
            EngineCommand::SwitchBranch(name) => {
                let repo = self.require_repo()?;
                self.backend.branch_switch(&repo, &name)?;
                self.refresh_branches_internal(&repo)?;
                self.refresh_status_internal(&repo, true)?;
                let _ = self.refresh_history_internal(&repo, Some(100));
                Ok(EngineOutcome::ok(format!("Switched to branch `{name}`")))
            }
            EngineCommand::MergeBranch { source, message } => self.execute_merge_branch(source, message),
            EngineCommand::ResolveConflict { path, resolution } => {
                let repo = self.require_repo()?;
                self.backend.resolve_conflict(&repo, &path, resolution)?;
                self.refresh_status_internal(&repo, false)?;
                self.load_working_file_preview(&repo, &path);
                Ok(EngineOutcome::ok(format!("Resolved conflict on `{path}` ({resolution:?})")))
            }
            EngineCommand::AbortMerge => {
                let repo = self.require_repo()?;
                self.backend.merge_abort(&repo)?;
                self.refresh_status_internal(&repo, true)?;
                self.preview = PreviewPayload::Empty;
                Ok(EngineOutcome::ok("Aborted active merge"))
            }
            EngineCommand::SelectWorkingFile(path) => {
                let repo = self.require_repo()?;
                self.selection = ActiveSelection::WorkingFile(path.clone());
                self.load_working_file_preview(&repo, &path);
                Ok(EngineOutcome::ok(format!("Selected `{path}`")))
            }
            EngineCommand::ForceTextPreview(path) => {
                let repo = self.require_repo()?;
                let full = repo.join(&path);
                match lorecraft_preview::read_bounded_text_preview(&path, &full, lorecraft_preview::FORCED_TEXT_PREVIEW_BYTES) {
                    Ok(model) => {
                        self.preview = PreviewPayload::Text { path: path.clone(), model };
                        Ok(EngineOutcome::ok(format!("Opened `{path}` as text preview")))
                    }
                    Err(msg) => {
                        self.preview = PreviewPayload::Error { path: path.clone(), message: msg };
                        Ok(EngineOutcome::ok(format!("Unable to decode `{path}` as text")))
                    }
                }
            }
            EngineCommand::SelectWorkingFolder(dir) => {
                let repo = self.require_repo()?;
                self.selection = ActiveSelection::WorkingFolder(dir.clone());
                self.load_folder_preview(&repo, &dir);
                Ok(EngineOutcome::ok(format!("Selected folder `{dir}`")))
            }
            EngineCommand::SelectHistoryFile { revision, file_path } => {
                let repo = self.require_repo()?;
                self.selection = ActiveSelection::HistoryRevision { revision: revision.clone(), file_path: Some(file_path.clone()) };
                self.load_history_file_preview(&repo, &revision, &file_path);
                Ok(EngineOutcome::ok(format!("Previewing `{file_path}` @ `{revision}`")))
            }
            EngineCommand::RestoreFileFromRevision { revision, file_path } => {
                let repo = self.require_repo()?;
                let target = repo.join(&file_path);
                self.backend.extract_file(&repo, &file_path, &revision, &target)?;
                let _ = self.backend.mark_dirty(&repo, std::slice::from_ref(&file_path));
                self.refresh_status_internal(&repo, false)?;
                Ok(EngineOutcome::ok(format!("Restored `{file_path}` from revision `{revision}`")))
            }
            EngineCommand::RunVerify => {
                let repo = self.require_repo()?;
                let report = self.backend.verify(&repo)?;
                let summary = report.summary.clone();
                self.last_maintenance = Some(report.clone());
                Ok(EngineOutcome { summary, commit_result: None, merge_outcome: None, maintenance: Some(report) })
            }
            EngineCommand::RunGc => {
                let repo = self.require_repo()?;
                let report = self.backend.gc(&repo)?;
                let summary = report.summary.clone();
                self.last_maintenance = Some(report.clone());
                self.storage_stats = self.backend.storage_stats(&repo, self.history.len() as u64).unwrap_or_default();
                Ok(EngineOutcome { summary, commit_result: None, merge_outcome: None, maintenance: Some(report) })
            }
            EngineCommand::RefreshStorageAndIgnore => {
                let repo = self.require_repo()?;
                self.storage_stats = self.backend.storage_stats(&repo, self.history.len() as u64)?;
                self.loreignore_text = self.backend.read_loreignore(&repo)?;
                self.local_server_status = self.server_mgr.status();
                Ok(EngineOutcome::ok("Refreshed storage stats and .loreignore"))
            }
            EngineCommand::SaveLoreIgnore(content) => {
                let repo = self.require_repo()?;
                self.backend.write_loreignore(&repo, &content)?;
                self.loreignore_text = content;
                self.refresh_status_internal(&repo, true)?;
                Ok(EngineOutcome::ok("Saved .loreignore and rescanned working tree"))
            }
            EngineCommand::RefreshTopologyAndSparse => {
                let repo = self.require_repo()?;
                self.topology = self.backend.workspace_topology(&repo)?;
                self.sparse_rules = self.backend.read_sparse_view(&repo)?;
                self.repo_subdirectories = scan_repo_subdirectories(&repo);
                Ok(EngineOutcome::ok("Refreshed Shared Store topology & sparse view"))
            }
            EngineCommand::SaveSparseView(rules) => {
                let repo = self.require_repo()?;
                self.backend.write_sparse_view(&repo, &rules)?;
                self.sparse_rules = rules;
                Ok(EngineOutcome::ok("Saved .lore/view sparse checkout rules"))
            }
            EngineCommand::RefreshLocksAndLinks => {
                let repo = self.require_repo()?;
                self.locks = self.backend.list_locks(&repo).unwrap_or_default();
                self.links = self.backend.list_links(&repo).unwrap_or_default();
                self.layers = self.backend.list_layers(&repo).unwrap_or_default();
                Ok(EngineOutcome::ok("Refreshed locks, sub-repo links, and local layers"))
            }
            EngineCommand::AcquireLock(path) => {
                let repo = self.require_repo()?;
                self.backend.lock_acquire(&repo, std::slice::from_ref(&path))?;
                self.locks = self.backend.list_locks(&repo).unwrap_or_default();
                Ok(EngineOutcome::ok(format!("Locked `{path}`")))
            }
            EngineCommand::ReleaseLock(path) => {
                let repo = self.require_repo()?;
                self.backend.lock_release(&repo, std::slice::from_ref(&path))?;
                self.locks = self.backend.list_locks(&repo).unwrap_or_default();
                Ok(EngineOutcome::ok(format!("Released lock on `{path}`")))
            }
            EngineCommand::StartLocalServer { data_dir } => {
                let Some(bin) = self.env_status.loreserver_path.clone() else {
                    return Err(EngineError::Io("`loreserver` binary was not found alongside `lore`".to_owned()));
                };
                self.local_server_status = self.server_mgr.start(&bin, &data_dir).map_err(EngineError::Io)?;
                Ok(EngineOutcome::ok(format!("Started local loreserver ({})", self.local_server_status.last_message)))
            }
            EngineCommand::StopLocalServer => {
                self.server_mgr.stop();
                self.local_server_status = self.server_mgr.status();
                Ok(EngineOutcome::ok("Stopped local loreserver"))
            }
            EngineCommand::PollLocalServer => {
                self.local_server_status = self.server_mgr.status();
                Ok(EngineOutcome::ok(self.local_server_status.last_message.clone()))
            }
        }
    }

    fn execute_merge_branch(&mut self, source: String, message: Option<String>) -> Result<EngineOutcome, EngineError> {
        let repo = self.require_repo()?;
        let outcome = self.backend.branch_merge(&repo, &source, message.as_deref())?;
        self.refresh_branches_internal(&repo)?;
        self.refresh_status_internal(&repo, false)?;
        let _ = self.refresh_history_internal(&repo, Some(100));

        if outcome.has_conflicts
            && let Some(first) = outcome.conflict_files.first().cloned()
        {
            self.selection = ActiveSelection::WorkingFile(first.clone());
            self.load_working_file_preview(&repo, &first);
        }

        let summary = if outcome.has_conflicts {
            format!("Merge paused with {} conflict(s) — resolve Mine vs Theirs", outcome.conflict_files.len())
        } else {
            format!("Merged branch `{source}` cleanly")
        };
        Ok(EngineOutcome { summary, commit_result: None, merge_outcome: Some(outcome), maintenance: None })
    }

    fn reset_repo_state(&mut self) {
        self.repo_dir = None;
        self.head = RepoHeadState::default();
        self.status_entries.clear();
        self.folder_groups.clear();
        self.branches.clear();
        self.history.clear();
        self.dag_layout.clear();
        self.active_revision_detail = None;
        self.file_history_modal = None;
        self.selection = ActiveSelection::None;
        self.preview = PreviewPayload::Empty;
        self.storage_stats = StorageStats::default();
        self.loreignore_text.clear();
        self.sparse_rules.clear();
        self.repo_subdirectories.clear();
        self.topology = WorkspaceTopology::default();
        self.locks.clear();
        self.links.clear();
        self.layers.clear();
    }

    fn require_repo(&self) -> Result<PathBuf, EngineError> {
        self.repo_dir.clone().ok_or(EngineError::NoActiveRepo)
    }

    fn open_repo_internal(&mut self, root: PathBuf) -> Result<(), EngineError> {
        self.reset_repo_state();
        self.repo_dir = Some(root.clone());
        self.refresh_status_internal(&root, true)?;
        let _ = self.refresh_branches_internal(&root);
        let _ = self.refresh_history_internal(&root, Some(100));
        self.storage_stats = self.backend.storage_stats(&root, self.history.len() as u64).unwrap_or_default();
        self.loreignore_text = self.backend.read_loreignore(&root).unwrap_or_default();
        self.sparse_rules = self.backend.read_sparse_view(&root).unwrap_or_default();
        self.repo_subdirectories = scan_repo_subdirectories(&root);
        if let Some(first) = self.status_entries.first().map(|e| e.path.clone()) {
            self.selection = ActiveSelection::WorkingFile(first.clone());
            self.load_working_file_preview(&root, &first);
        }
        Ok(())
    }

    fn refresh_status_internal(&mut self, repo: &Path, full_scan: bool) -> Result<(), EngineError> {
        let snap = self.backend.status(repo, full_scan)?;
        self.head = snap.head;
        self.status_entries = snap.entries;
        self.folder_groups = group_entries_by_folder(&self.status_entries);
        Ok(())
    }

    fn refresh_branches_internal(&mut self, repo: &Path) -> Result<(), EngineError> {
        self.branches = self.backend.branches(repo)?;
        Ok(())
    }

    fn refresh_history_internal(&mut self, repo: &Path, limit: Option<usize>) -> Result<(), EngineError> {
        self.history = self.backend.history(repo, limit)?;
        self.dag_layout = compute_dag_layout(&self.history);
        Ok(())
    }

    fn load_working_file_preview(&mut self, repo: &Path, repo_path: &str) {
        let entry = self.status_entries.iter().find(|e| e.path == repo_path);
        let is_conflict = entry.is_some_and(|e| e.conflict_unresolved);
        let action = entry.map_or(ChangeAction::Modify, |e| e.action);
        let detail = self.backend.file_info(repo, repo_path).ok();

        let temp_dir = tempfile::tempdir().ok();
        let ext = Path::new(repo_path).extension().and_then(|e| e.to_str()).unwrap_or("bin");

        // Conflict visual resolver (`D06`): extract Mine (`head.revision`) vs Theirs (`head.revision_merged`)
        if is_conflict
            && self.head.is_merging()
            && let Some(tmp) = temp_dir.as_ref()
        {
            let mine_out = tmp.path().join(format!("mine.{ext}"));
            let theirs_out = tmp.path().join(format!("theirs.{ext}"));
            let mine_ok = self.backend.extract_file(repo, repo_path, &self.head.revision, &mine_out).is_ok() && mine_out.is_file();
            let theirs_ok = self.backend.extract_file(repo, repo_path, &self.head.revision_merged, &theirs_out).is_ok() && theirs_out.is_file();
            let inner = inspect_file_pair(repo_path, mine_ok.then_some(mine_out.as_path()), theirs_ok.then_some(theirs_out.as_path()), detail);
            let mine_short = self.head.revision.get(..8).unwrap_or(&self.head.revision);
            let theirs_short = self.head.revision_merged.get(..8).unwrap_or(&self.head.revision_merged);
            self.preview = PreviewPayload::Conflict {
                path: repo_path.to_owned(),
                mine_label: format!("Mine ({} · {mine_short})", self.head.branch_name),
                theirs_label: format!("Theirs (incoming · {theirs_short})"),
                inner: Box::new(inner),
            };
            return;
        }

        let working_file = repo.join(repo_path);
        let new_file = (action != ChangeAction::Delete && working_file.is_file()).then_some(working_file.as_path());
        let mut extracted_old: Option<PathBuf> = None;

        if action != ChangeAction::Add
            && self.head.revision_number > 0
            && let Some(tmp) = temp_dir.as_ref()
        {
            let dest = tmp.path().join(format!("baseline.{ext}"));
            let rev_spec = if self.head.revision.is_empty() { self.head.revision_number.to_string() } else { self.head.revision.clone() };
            if self.backend.extract_file(repo, repo_path, &rev_spec, &dest).is_ok() && dest.is_file() {
                extracted_old = Some(dest);
            }
        }

        self.preview = inspect_file_pair(repo_path, extracted_old.as_deref(), new_file, detail);
    }

    fn load_folder_preview(&mut self, repo: &Path, dir: &str) {
        let Some(group) = self.folder_groups.iter().find(|g| g.dir == dir).cloned() else {
            self.preview = PreviewPayload::Empty;
            return;
        };
        let mut thumbnails = Vec::new();
        for entry in group.entries.iter().filter(|e| e.action != ChangeAction::Delete && is_image_path(&e.path)).take(16) {
            let full = repo.join(&entry.path);
            if let Ok(bmp) = load_thumbnail_bitmap(&full) {
                thumbnails.push((entry.path.clone(), bmp));
            }
        }
        self.preview = PreviewPayload::Folder { group, thumbnails };
    }

    fn load_history_file_preview(&mut self, repo: &Path, revision: &str, repo_path: &str) {
        let Ok(tmp) = tempfile::tempdir() else {
            self.preview = PreviewPayload::Error { path: repo_path.to_owned(), message: "failed to allocate temp dir".to_owned() };
            return;
        };
        let ext = Path::new(repo_path).extension().and_then(|e| e.to_str()).unwrap_or("bin");
        let new_out = tmp.path().join(format!("rev_new.{ext}"));
        let new_ok = self.backend.extract_file(repo, repo_path, revision, &new_out).is_ok() && new_out.is_file();

        let parent_rev = self
            .active_revision_detail
            .as_ref()
            .filter(|d| d.summary.revision == revision || d.summary.revision_number.to_string() == revision)
            .and_then(|d| d.summary.parents.first().cloned());

        let old_out = tmp.path().join(format!("rev_old.{ext}"));
        let old_ok = parent_rev.as_deref().is_some_and(|p| self.backend.extract_file(repo, repo_path, p, &old_out).is_ok() && old_out.is_file());

        let detail = self.backend.file_info(repo, repo_path).ok();
        self.preview = inspect_file_pair(repo_path, old_ok.then_some(old_out.as_path()), new_ok.then_some(new_out.as_path()), detail);
    }
}

/// Scans up to 2 levels of repository subdirectories (excluding `.lore/` & `.git/`) for the Visual Sparse Tree Picker (`R02`).
fn scan_repo_subdirectories(repo: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(level1) = std::fs::read_dir(repo) else {
        return out;
    };
    for entry in level1.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == ".lore" || name == ".git" || name == "target" {
            continue;
        }
        out.push(format!("{name}/"));
        if let Ok(level2) = std::fs::read_dir(&p) {
            for sub in level2.flatten() {
                if sub.path().is_dir() {
                    let sub_name = sub.file_name().to_string_lossy().into_owned();
                    out.push(format!("{name}/{sub_name}/"));
                }
            }
        }
    }
    out.sort();
    out
}
