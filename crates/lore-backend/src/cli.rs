//! `CliJsonBackend` implementation invoking the external `lore` executable with `--json`.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::ndjson::{
    CompletionTracker, FileHistoryStreamBuilder, RawLoreEvent, RevisionStreamBuilder, parse_branch_entry, parse_commit_progress, parse_complete,
    parse_file_info, parse_instance_entry, parse_layer_entry, parse_link_entry, parse_lock_entry, parse_ndjson_line, parse_revision_delta,
    parse_status_file, parse_status_revision,
};
use crate::types::{
    BranchInfo, CommitResult, ConflictResolution, CreateRepoRequest, FileDetailInfo, FileHistoryEntry, FileLockEntry, LoreEnvStatus,
    MaintenanceReport, MergeOutcome, RepoHeadState, RepoLayerEntry, RepoLinkEntry, RevisionDetail, RevisionSummary, SparseViewRule, StatusEntry,
    StatusSnapshot, StorageStats, TransferProgress, WorkspaceTopology,
};
use crate::{BackendError, LoreBackend};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Lore backend driven by the local `lore` CLI binary over streaming NDJSON (`--json`).
#[derive(Clone, Debug)]
pub struct CliJsonBackend {
    configured_lore_path: Option<PathBuf>,
    default_identity: Option<String>,
}

impl Default for CliJsonBackend {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl CliJsonBackend {
    /// Creates a CLI backend with an optional explicit binary path and fallback commit identity.
    #[must_use]
    pub fn new(configured_lore_path: Option<PathBuf>, default_identity: Option<String>) -> Self {
        Self { configured_lore_path, default_identity }
    }

    /// Updates the configured explicit `lore` executable path.
    pub fn set_lore_path(&mut self, path: Option<PathBuf>) {
        self.configured_lore_path = path;
    }

    /// Updates the fallback commit identity passed when creating or committing offline.
    pub fn set_default_identity(&mut self, identity: Option<String>) {
        self.default_identity = identity.filter(|s| !s.trim().is_empty());
    }

    /// Resolves the `lore` executable path via configured override, `PATH`, or standard local install dirs.
    #[must_use]
    pub fn resolve_lore_binary(&self) -> Option<PathBuf> {
        if let Some(p) = &self.configured_lore_path
            && p.is_file()
        {
            return Some(p.clone());
        }
        find_executable("lore")
    }

    /// Resolves `loreserver` alongside `lore` or on `PATH`.
    #[must_use]
    pub fn resolve_loreserver_binary(&self) -> Option<PathBuf> {
        if let Some(lore) = self.resolve_lore_binary()
            && let Some(parent) = lore.parent()
        {
            let name = if cfg!(windows) { "loreserver.exe" } else { "loreserver" };
            let sibling = parent.join(name);
            if sibling.is_file() {
                return Some(sibling);
            }
        }
        find_executable("loreserver")
    }

    fn run_json_stream<F>(&self, cwd: &Path, args: &[String], mut on_event: F) -> Result<Vec<String>, BackendError>
    where
        F: FnMut(&RawLoreEvent),
    {
        let bin = self.resolve_lore_binary().ok_or(BackendError::LoreNotFound)?;
        let mut cmd = Command::new(&bin);
        cmd.current_dir(cwd)
            .arg("--json")
            .arg("--no-pager")
            .arg("--non-interactive")
            .arg("--event-interval")
            .arg("100")
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd.spawn().map_err(|err| BackendError::SpawnFailed { program: bin.display().to_string(), reason: err.to_string() })?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let stderr_handle = std::thread::spawn(move || {
            let mut lines = Vec::new();
            if let Some(err_stream) = stderr {
                let reader = BufReader::new(err_stream);
                for line in reader.lines().map_while(Result::ok) {
                    if !line.trim().is_empty() {
                        lines.push(line);
                    }
                }
            }
            lines
        });

        let mut tracker = CompletionTracker::default();
        let mut logs = Vec::new();

        if let Some(out_stream) = stdout {
            let reader = BufReader::new(out_stream);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(ev) = parse_ndjson_line(&line) {
                    if let Some(complete) = parse_complete(&ev) {
                        tracker.push(complete);
                    } else if ev.tag_name == "log"
                        && let Some(msg) = ev.data.get("message").and_then(serde_json::Value::as_str)
                    {
                        logs.push(msg.to_owned());
                    }
                    on_event(&ev);
                } else if !line.trim().is_empty() {
                    logs.push(line);
                }
            }
        }

        let status = child.wait().map_err(|err| BackendError::Io(err.to_string()))?;
        let stderr_lines = stderr_handle.join().unwrap_or_default();

        if let Err(msg) = tracker.check_outcome() {
            return Err(BackendError::CommandFailed(msg));
        }

        if !status.success() && !stderr_lines.is_empty() {
            return Err(BackendError::CommandFailed(stderr_lines.join("\n")));
        }

        logs.extend(stderr_lines);
        Ok(logs)
    }

    fn maybe_identity_args(&self, args: &mut Vec<String>) {
        if let Some(id) = &self.default_identity {
            args.push("--identity".to_owned());
            args.push(id.clone());
        }
    }

    fn maybe_offline_flag(&self, repo_dir: &Path, args: &mut Vec<String>) {
        if is_offline_repo(repo_dir) {
            args.push("--offline".to_owned());
        }
    }
}

/// Checks `.lore/config` (or `.lore/repository.json`) to determine if the repository has no configured remote URL.
fn is_offline_repo(repo_dir: &Path) -> bool {
    let lore_dir = repo_dir.join(".lore");
    for candidate in ["config", "config.json", "repository.json"] {
        if let Ok(text) = std::fs::read_to_string(lore_dir.join(candidate)) {
            if text.contains("http://") || text.contains("https://") {
                return false;
            }
            if text.contains("remote_url") || text.contains("remoteUrl") {
                return true;
            }
        }
    }
    true
}

impl LoreBackend for CliJsonBackend {
    fn probe_environment(&self) -> LoreEnvStatus {
        let lore_path = self.resolve_lore_binary();
        let loreserver_path = self.resolve_loreserver_binary();
        let lore_version = lore_path.as_ref().and_then(|bin| {
            let mut cmd = Command::new(bin);
            cmd.arg("--version");
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            cmd.output().ok().and_then(|out| {
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                    (!s.is_empty()).then_some(s)
                } else {
                    None
                }
            })
        });
        LoreEnvStatus { lore_path, lore_version, loreserver_path }
    }

    fn create_offline_repo(&self, req: &CreateRepoRequest) -> Result<PathBuf, BackendError> {
        if req.repo_name.trim().is_empty() {
            return Err(BackendError::InvalidArgument("repository name must not be empty".to_owned()));
        }
        if req.identity.trim().is_empty() {
            return Err(BackendError::InvalidArgument("commit identity is required for offline Lore repositories".to_owned()));
        }
        std::fs::create_dir_all(&req.target_dir).map_err(|err| BackendError::Io(err.to_string()))?;

        let args = vec![
            "--offline".to_owned(),
            "--identity".to_owned(),
            req.identity.trim().to_owned(),
            "repository".to_owned(),
            "create".to_owned(),
            req.repo_name.trim().to_owned(),
        ];
        self.run_json_stream(&req.target_dir, &args, |_| {})?;

        if let Some(ignore_text) = &req.loreignore_content
            && !ignore_text.trim().is_empty()
        {
            let ignore_path = req.target_dir.join(".loreignore");
            if !ignore_path.exists() {
                std::fs::write(&ignore_path, ignore_text).map_err(|err| BackendError::Io(err.to_string()))?;
            }
        }
        Ok(req.target_dir.clone())
    }

    fn status(&self, repo_dir: &Path, full_scan: bool) -> Result<StatusSnapshot, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.push("status".to_owned());
        if full_scan {
            args.push("--scan".to_owned());
        }
        let mut head = RepoHeadState::default();
        let mut entries: Vec<StatusEntry> = Vec::new();
        self.run_json_stream(repo_dir, &args, |ev| match ev.tag_name.as_str() {
            "repositoryStatusRevision" => head = parse_status_revision(&ev.data),
            "repositoryStatusFile" => {
                let entry = parse_status_file(&ev.data);
                if !entry.path.is_empty() && !entry.is_dir {
                    entries.push(entry);
                }
            }
            _ => {}
        })?;
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(StatusSnapshot { head, entries })
    }

    fn mark_dirty(&self, repo_dir: &Path, paths: &[String]) -> Result<(), BackendError> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut args = vec!["dirty".to_owned()];
        args.extend(paths.iter().cloned());
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn stage(&self, repo_dir: &Path, paths: &[String]) -> Result<(), BackendError> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut args = vec!["stage".to_owned()];
        args.extend(paths.iter().cloned());
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn unstage(&self, repo_dir: &Path, paths: &[String]) -> Result<(), BackendError> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut args = vec!["unstage".to_owned()];
        args.extend(paths.iter().cloned());
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn reset_files(&self, repo_dir: &Path, paths: &[String], purge_untracked: bool) -> Result<(), BackendError> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.push("reset".to_owned());
        if purge_untracked {
            args.push("--purge".to_owned());
        }
        args.extend(paths.iter().cloned());
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn commit(
        &self,
        repo_dir: &Path,
        message: &str,
        metadata: &BTreeMap<String, String>,
        amend: bool,
        mut on_progress: Option<&mut dyn FnMut(TransferProgress)>,
    ) -> Result<CommitResult, BackendError> {
        let trimmed = message.trim();
        if trimmed.is_empty() {
            return Err(BackendError::InvalidArgument("commit message cannot be empty".to_owned()));
        }

        if !amend && !metadata.is_empty() {
            let mut meta_args = vec!["revision".to_owned(), "metadata".to_owned(), "set".to_owned()];
            for (k, v) in metadata {
                let key = k.trim();
                if !key.is_empty() {
                    meta_args.push(key.to_owned());
                    meta_args.push(v.trim().to_owned());
                }
            }
            if meta_args.len() > 3 {
                self.run_json_stream(repo_dir, &meta_args, |_| {})?;
            }
        }

        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        self.maybe_identity_args(&mut args);
        if amend {
            args.push("revision".to_owned());
            args.push("amend".to_owned());
            args.push(trimmed.to_owned());
        } else {
            args.push("commit".to_owned());
            args.push(trimmed.to_owned());
        }

        let mut revision = String::new();
        let mut revision_number = 0u64;
        let mut files_committed = 0u64;
        let mut bytes_committed = 0u64;

        self.run_json_stream(repo_dir, &args, |ev| match ev.tag_name.as_str() {
            "revisionCommitProgress" | "revisionCommitEnd" => {
                let prog = parse_commit_progress(&ev.tag_name, &ev.data);
                if ev.tag_name == "revisionCommitEnd" {
                    files_committed = prog.files_done;
                    bytes_committed = prog.bytes_transferred;
                }
                if let Some(cb) = on_progress.as_deref_mut() {
                    cb(prog);
                }
            }
            "revisionCommitRevision" | "revisionInfo" => {
                if let Some(r) = ev.data.get("revision").and_then(serde_json::Value::as_str) {
                    revision = r.to_owned();
                }
                if let Some(n) = ev.data.get("revisionNumber").and_then(serde_json::Value::as_u64) {
                    revision_number = n;
                }
            }
            _ => {}
        })?;

        Ok(CommitResult { revision, revision_number, files_committed, bytes_committed })
    }

    fn history(&self, repo_dir: &Path, limit: Option<usize>) -> Result<Vec<RevisionSummary>, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.push("history".to_owned());
        if let Some(max) = limit {
            args.push(max.to_string());
        }
        let mut builder = RevisionStreamBuilder::default();
        self.run_json_stream(repo_dir, &args, |ev| match ev.tag_name.as_str() {
            "revisionHistoryEntry" => builder.push_revision_header(&ev.data),
            "metadata" => builder.apply_metadata(&ev.data),
            _ => {}
        })?;
        Ok(builder.finish())
    }

    fn revision_info(&self, repo_dir: &Path, revision_spec: &str) -> Result<RevisionDetail, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["revision".to_owned(), "info".to_owned(), "--delta".to_owned(), revision_spec.to_owned()]);
        let mut builder = RevisionStreamBuilder::default();
        let mut deltas = Vec::new();
        self.run_json_stream(repo_dir, &args, |ev| match ev.tag_name.as_str() {
            "revisionInfo" => builder.push_revision_header(&ev.data),
            "metadata" => builder.apply_metadata(&ev.data),
            "revisionInfoDelta" => {
                let d = parse_revision_delta(&ev.data);
                if !d.path.is_empty() && d.is_file {
                    deltas.push(d);
                }
            }
            _ => {}
        })?;
        let summary =
            builder.finish().into_iter().next().ok_or_else(|| BackendError::CommandFailed(format!("revision `{revision_spec}` not found")))?;
        deltas.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(RevisionDetail { summary, deltas })
    }

    fn revision_revert(&self, repo_dir: &Path, revision_spec: &str) -> Result<(), BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        self.maybe_identity_args(&mut args);
        args.extend(["revision".to_owned(), "revert".to_owned(), revision_spec.to_owned()]);
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn revision_cherry_pick(&self, repo_dir: &Path, revision_spec: &str) -> Result<(), BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        self.maybe_identity_args(&mut args);
        args.extend(["revision".to_owned(), "cherry-pick".to_owned(), revision_spec.to_owned()]);
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn file_info(&self, repo_dir: &Path, repo_path: &str) -> Result<FileDetailInfo, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["file".to_owned(), "info".to_owned(), repo_path.to_owned()]);
        let mut detail = FileDetailInfo { path: repo_path.to_owned(), ..FileDetailInfo::default() };
        self.run_json_stream(repo_dir, &args, |ev| {
            if ev.tag_name == "fileInfo" {
                detail = parse_file_info(&ev.data);
            }
        })?;

        // Best-effort query of Lore file dependencies (`lore file dependency list <path>`).
        let dep_args = vec!["file".to_owned(), "dependency".to_owned(), "list".to_owned(), repo_path.to_owned()];
        let mut deps = Vec::new();
        let _ = self.run_json_stream(repo_dir, &dep_args, |ev| {
            if let Some(d) =
                ev.data.get("dependency").or_else(|| ev.data.get("target")).or_else(|| ev.data.get("path")).and_then(serde_json::Value::as_str)
                && !d.is_empty()
                && d != repo_path
            {
                deps.push(d.to_owned());
            }
        });
        deps.sort();
        deps.dedup();
        detail.dependencies = deps;
        Ok(detail)
    }

    fn file_history(&self, repo_dir: &Path, repo_path: &str) -> Result<Vec<FileHistoryEntry>, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["file".to_owned(), "history".to_owned(), repo_path.to_owned()]);
        let mut builder = FileHistoryStreamBuilder::default();
        self.run_json_stream(repo_dir, &args, |ev| match ev.tag_name.as_str() {
            "fileHistory" => builder.push_header(&ev.data),
            "metadata" => builder.apply_metadata(&ev.data),
            _ => {}
        })?;
        Ok(builder.finish())
    }

    fn branches(&self, repo_dir: &Path) -> Result<Vec<BranchInfo>, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["branch".to_owned(), "list".to_owned()]);
        let mut out = Vec::new();
        self.run_json_stream(repo_dir, &args, |ev| {
            if ev.tag_name == "branchListEntry" {
                let b = parse_branch_entry(&ev.data);
                if !b.name.is_empty() {
                    out.push(b);
                }
            }
        })?;
        Ok(out)
    }

    fn branch_create(&self, repo_dir: &Path, name: &str) -> Result<(), BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        self.maybe_identity_args(&mut args);
        args.extend(["branch".to_owned(), "create".to_owned(), name.trim().to_owned()]);
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn branch_switch(&self, repo_dir: &Path, name: &str) -> Result<(), BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["branch".to_owned(), "switch".to_owned(), name.trim().to_owned()]);
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn branch_merge(&self, repo_dir: &Path, source_branch: &str, message: Option<&str>) -> Result<MergeOutcome, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        self.maybe_identity_args(&mut args);
        args.extend(["branch".to_owned(), "merge".to_owned(), source_branch.trim().to_owned()]);
        if let Some(msg) = message
            && !msg.trim().is_empty()
        {
            args.push("--message".to_owned());
            args.push(msg.trim().to_owned());
        }
        let mut outcome = MergeOutcome::default();
        self.run_json_stream(repo_dir, &args, |ev| match ev.tag_name.as_str() {
            "branchMergeConflictFile" => {
                if let Some(p) = ev.data.get("path").and_then(serde_json::Value::as_str)
                    && !p.is_empty()
                {
                    outcome.conflict_files.push(p.to_owned());
                    outcome.has_conflicts = true;
                }
            }
            "branchMergeStartEnd" if ev.data.get("hasConflicts").and_then(serde_json::Value::as_u64).unwrap_or(0) != 0 => {
                outcome.has_conflicts = true;
            }
            _ => {}
        })?;
        Ok(outcome)
    }

    fn resolve_conflict(&self, repo_dir: &Path, repo_path: &str, resolution: ConflictResolution) -> Result<(), BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["branch".to_owned(), "merge".to_owned(), "resolve".to_owned()]);
        match resolution {
            ConflictResolution::Mine => args.push("mine".to_owned()),
            ConflictResolution::Theirs => args.push("theirs".to_owned()),
            ConflictResolution::WorkingCopy => {}
        }
        args.push(repo_path.to_owned());
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn merge_abort(&self, repo_dir: &Path) -> Result<(), BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["branch".to_owned(), "merge".to_owned(), "abort".to_owned()]);
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn extract_file(&self, repo_dir: &Path, repo_path: &str, revision_spec: &str, output_file: &Path) -> Result<(), BackendError> {
        if let Some(parent) = output_file.parent() {
            std::fs::create_dir_all(parent).map_err(|err| BackendError::Io(err.to_string()))?;
        }
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend([
            "file".to_owned(),
            "write".to_owned(),
            "--path".to_owned(),
            repo_path.to_owned(),
            "--revision".to_owned(),
            revision_spec.to_owned(),
            "--output".to_owned(),
            output_file.display().to_string(),
        ]);
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn verify(&self, repo_dir: &Path) -> Result<MaintenanceReport, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["repository".to_owned(), "verify".to_owned()]);
        match self.run_json_stream(repo_dir, &args, |_| {}) {
            Ok(logs) => Ok(MaintenanceReport {
                operation: "verify".to_owned(),
                succeeded: true,
                summary: "Repository integrity verified (BLAKE3 trees & fragments intact).".to_owned(),
                log_lines: logs,
            }),
            Err(err) => Ok(MaintenanceReport { operation: "verify".to_owned(), succeeded: false, summary: err.to_string(), log_lines: Vec::new() }),
        }
    }

    fn gc(&self, repo_dir: &Path) -> Result<MaintenanceReport, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["repository".to_owned(), "gc".to_owned()]);
        let logs = self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(MaintenanceReport {
            operation: "gc".to_owned(),
            succeeded: true,
            summary: "Local store garbage collection completed.".to_owned(),
            log_lines: logs,
        })
    }

    fn storage_stats(&self, repo_dir: &Path, revision_count: u64) -> Result<StorageStats, BackendError> {
        let (lore_store_bytes, store_object_count) = dir_disk_usage(&repo_dir.join(".lore"), false);
        let (working_tree_bytes, working_file_count) = dir_disk_usage(repo_dir, true);
        let revs = revision_count.max(1);
        let estimated_logical_bytes = working_tree_bytes.saturating_mul(revs);
        let saved_bytes = estimated_logical_bytes.saturating_sub(lore_store_bytes);
        Ok(StorageStats {
            working_tree_bytes,
            working_file_count,
            lore_store_bytes,
            store_object_count,
            revision_count,
            estimated_logical_bytes,
            saved_bytes,
        })
    }

    fn read_loreignore(&self, repo_dir: &Path) -> Result<String, BackendError> {
        let p = repo_dir.join(".loreignore");
        if !p.exists() {
            return Ok(String::new());
        }
        std::fs::read_to_string(&p).map_err(|e| BackendError::Io(e.to_string()))
    }

    fn write_loreignore(&self, repo_dir: &Path, content: &str) -> Result<(), BackendError> {
        let p = repo_dir.join(".loreignore");
        std::fs::write(&p, content).map_err(|e| BackendError::Io(e.to_string()))
    }

    fn read_sparse_view(&self, repo_dir: &Path) -> Result<Vec<SparseViewRule>, BackendError> {
        let p = repo_dir.join(".lore").join("view");
        if !p.exists() {
            return Ok(Vec::new());
        }
        let text = std::fs::read_to_string(&p).map_err(|e| BackendError::Io(e.to_string()))?;
        let mut rules = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix('-') {
                rules.push(SparseViewRule { include: false, pattern: rest.trim().to_owned() });
            } else if let Some(rest) = trimmed.strip_prefix('+') {
                rules.push(SparseViewRule { include: true, pattern: rest.trim().to_owned() });
            } else {
                rules.push(SparseViewRule { include: true, pattern: trimmed.to_owned() });
            }
        }
        Ok(rules)
    }

    fn write_sparse_view(&self, repo_dir: &Path, rules: &[SparseViewRule]) -> Result<(), BackendError> {
        let p = repo_dir.join(".lore").join("view");
        let mut out = String::from("# Managed by LoreCraft Sparse View Picker\n");
        for r in rules {
            let prefix = if r.include { "+" } else { "-" };
            out.push_str(&format!("{prefix}{}\n", r.pattern.trim()));
        }
        std::fs::write(&p, out).map_err(|e| BackendError::Io(e.to_string()))
    }

    fn list_locks(&self, repo_dir: &Path) -> Result<Vec<FileLockEntry>, BackendError> {
        let args = vec!["lock".to_owned(), "query".to_owned()];
        let mut out = Vec::new();
        match self.run_json_stream(repo_dir, &args, |ev| {
            if let Some(lock) = parse_lock_entry(&ev.data) {
                out.push(lock);
            }
        }) {
            Ok(_) => Ok(out),
            Err(BackendError::CommandFailed(msg)) if msg.contains("No remote") => Ok(Vec::new()),
            Err(err) => Err(err),
        }
    }

    fn lock_acquire(&self, repo_dir: &Path, paths: &[String]) -> Result<(), BackendError> {
        let mut args = Vec::new();
        self.maybe_identity_args(&mut args);
        args.extend(["lock".to_owned(), "acquire".to_owned()]);
        args.extend(paths.iter().cloned());
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn lock_release(&self, repo_dir: &Path, paths: &[String]) -> Result<(), BackendError> {
        let mut args = Vec::new();
        self.maybe_identity_args(&mut args);
        args.extend(["lock".to_owned(), "release".to_owned()]);
        args.extend(paths.iter().cloned());
        self.run_json_stream(repo_dir, &args, |_| {})?;
        Ok(())
    }

    fn list_links(&self, repo_dir: &Path) -> Result<Vec<RepoLinkEntry>, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["link".to_owned(), "list".to_owned()]);
        let mut out = Vec::new();
        match self.run_json_stream(repo_dir, &args, |ev| {
            if let Some(link) = parse_link_entry(&ev.data) {
                out.push(link);
            }
        }) {
            Ok(_) => Ok(out),
            Err(_) => Ok(Vec::new()),
        }
    }

    fn list_layers(&self, repo_dir: &Path) -> Result<Vec<RepoLayerEntry>, BackendError> {
        let mut args = Vec::new();
        self.maybe_offline_flag(repo_dir, &mut args);
        args.extend(["layer".to_owned(), "list".to_owned()]);
        let mut out = Vec::new();
        match self.run_json_stream(repo_dir, &args, |ev| {
            if let Some(layer) = parse_layer_entry(&ev.data) {
                out.push(layer);
            }
        }) {
            Ok(_) => Ok(out),
            Err(_) => Ok(Vec::new()),
        }
    }

    fn workspace_topology(&self, repo_dir: &Path) -> Result<WorkspaceTopology, BackendError> {
        let mut topo = WorkspaceTopology::default();
        let ss_args = vec!["shared-store".to_owned(), "info".to_owned()];
        match self.run_json_stream(repo_dir, &ss_args, |ev| {
            if let Some(p) = ev.data.get("path").and_then(serde_json::Value::as_str)
                && !p.is_empty()
            {
                topo.shared_store_path = Some(p.to_owned());
            }
        }) {
            Ok(_) => {
                if topo.shared_store_path.is_none() {
                    topo.shared_store_note = "Standalone local store (.lore/) — start local loreserver to attach a Shared Store.".to_owned();
                } else {
                    topo.shared_store_note = "Connected to Shared Store".to_owned();
                }
            }
            Err(err) => {
                topo.shared_store_note = format!("Standalone offline repository ({err})");
            }
        }

        let inst_args = vec!["repository".to_owned(), "instance".to_owned(), "list".to_owned()];
        let _ = self.run_json_stream(repo_dir, &inst_args, |ev| {
            if let Some(inst) = parse_instance_entry(&ev.data) {
                topo.instances.push(inst);
            }
        });
        if topo.instances.is_empty() {
            topo.instances.push(crate::types::InstanceEntry {
                id: "primary".to_owned(),
                path: repo_dir.display().to_string(),
                branch: "current".to_owned(),
                is_current: true,
            });
        }
        Ok(topo)
    }
}

fn dir_disk_usage(root: &Path, skip_lore_dir: bool) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut count = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if skip_lore_dir && path.file_name().is_some_and(|n| n == ".lore" || n == ".git") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                bytes = bytes.saturating_add(meta.len());
                count = count.saturating_add(1);
            }
        }
    }
    (bytes, count)
}

fn find_executable(stem: &str) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) { format!("{stem}.exe") } else { stem.to_owned() };

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        for sub in ["bin", ".local/bin", ".cargo/bin"] {
            let candidate = PathBuf::from(&home).join(sub).join(&exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
