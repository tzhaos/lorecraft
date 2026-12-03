//! Streaming NDJSON event parser for `lore --json`.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::types::{
    BranchInfo, ChangeAction, FileDetailInfo, FileHistoryEntry, FileLockEntry, InstanceEntry, RepoHeadState, RepoLayerEntry, RepoLinkEntry,
    RevisionDeltaEntry, RevisionSummary, StatusEntry, TransferProgress, ZERO_HASH,
};

/// Raw NDJSON envelope emitted by `lore --json`.
#[derive(Clone, Debug, Deserialize)]
pub struct RawLoreEvent {
    #[serde(rename = "tagName")]
    pub tag_name: String,
    #[serde(default)]
    pub data: Value,
}

/// Typed `complete` frame payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompleteEvent {
    pub status: i64,
    pub error_code: i64,
    pub message: String,
}

/// Tracks primary and trailing `complete` frames from a single `lore --json` invocation.
#[derive(Clone, Debug, Default)]
pub struct CompletionTracker {
    frames: Vec<CompleteEvent>,
}

impl CompletionTracker {
    /// Records a parsed `complete` event.
    pub fn push(&mut self, event: CompleteEvent) {
        self.frames.push(event);
    }

    /// Evaluates whether the command succeeded, tolerating offline trailing `status: 111`
    /// (`No remote configured`) only when an earlier primary `complete` frame reported `status == 0`.
    pub fn check_outcome(&self) -> Result<(), String> {
        let Some(first) = self.frames.first() else {
            return Ok(());
        };
        if first.status != 0 {
            let msg = if first.message.is_empty() { format!("lore command failed with status {}", first.status) } else { first.message.clone() };
            return Err(msg);
        }
        for extra in self.frames.iter().skip(1) {
            if extra.status == 0 || is_benign_offline_remote_error(extra) {
                continue;
            }
            let msg = if extra.message.is_empty() { format!("lore command failed with status {}", extra.status) } else { extra.message.clone() };
            return Err(msg);
        }
        Ok(())
    }
}

fn is_benign_offline_remote_error(ev: &CompleteEvent) -> bool {
    ev.status == 111 || ev.error_code == 111 || ev.message.eq_ignore_ascii_case("No remote configured")
}

/// Parses a single NDJSON line, returning `None` for blank or non-JSON diagnostic lines.
#[must_use]
pub fn parse_ndjson_line(line: &str) -> Option<RawLoreEvent> {
    let trimmed = line.trim();
    if !trimmed.starts_with('{') {
        return None;
    }
    serde_json::from_str::<RawLoreEvent>(trimmed).ok()
}

/// Extracts a `CompleteEvent` if `ev.tag_name == "complete"`.
#[must_use]
pub fn parse_complete(ev: &RawLoreEvent) -> Option<CompleteEvent> {
    if ev.tag_name != "complete" {
        return None;
    }
    let status = ev.data.get("status").and_then(Value::as_i64).unwrap_or(0);
    let error = ev.data.get("error");
    let error_code = error.and_then(|e| e.get("errorCode")).and_then(Value::as_i64).unwrap_or(status);
    let message = error.and_then(|e| e.get("message")).and_then(Value::as_str).unwrap_or("").to_owned();
    Some(CompleteEvent { status, error_code, message })
}

/// Parses a `repositoryStatusRevision` event into [`RepoHeadState`].
#[must_use]
pub fn parse_status_revision(data: &Value) -> RepoHeadState {
    RepoHeadState {
        repository_id: str_field(data, "repository"),
        branch_id: str_field(data, "branch"),
        branch_name: str_field(data, "branchName"),
        revision: str_field(data, "revision"),
        revision_number: u64_field(data, "revisionNumber"),
        revision_merged: str_field(data, "revisionMerged"),
        remote_available: u64_field(data, "remoteAvailable") != 0,
        is_local_ahead: u64_field(data, "isLocalAhead"),
        is_remote_ahead: u64_field(data, "isRemoteAhead"),
    }
}

/// Parses a `repositoryStatusFile` event into [`StatusEntry`].
#[must_use]
pub fn parse_status_file(data: &Value) -> StatusEntry {
    let from = str_field(data, "fromPath");
    let conflict = bool_field(data, "flagConflict");
    let conflict_unresolved = bool_field(data, "flagConflictUnresolved");
    let mut action = ChangeAction::from_lore_str(&str_field(data, "action"));
    // Lore emits `action: "keep"` for modified tracked files that remain in the tree;
    // map non-conflicting `Keep` cleanly to `Modify` so UI badges show amber `M` instead of `!`.
    if action == ChangeAction::Keep && !conflict_unresolved {
        action = ChangeAction::Modify;
    }
    StatusEntry {
        path: str_field(data, "path"),
        from_path: (!from.is_empty()).then_some(from),
        size: u64_field(data, "size"),
        action,
        is_dir: str_field(data, "type").eq_ignore_ascii_case("directory"),
        staged: bool_field(data, "flagStaged"),
        dirty: bool_field(data, "flagDirty"),
        conflict,
        conflict_unresolved,
    }
}

/// Parses a `fileInfo` event into [`FileDetailInfo`].
#[must_use]
pub fn parse_file_info(data: &Value) -> FileDetailInfo {
    FileDetailInfo {
        path: str_field(data, "path"),
        hash: str_field(data, "hash"),
        local_hash: str_field(data, "localHash"),
        context: str_field(data, "context"),
        repo_size: u64_field(data, "size"),
        local_size: u64_field(data, "localSize"),
        dependencies: Vec::new(),
    }
}

/// Parses a `branchListEntry` event into [`BranchInfo`].
#[must_use]
pub fn parse_branch_entry(data: &Value) -> BranchInfo {
    BranchInfo {
        id: str_field(data, "id"),
        name: str_field(data, "name"),
        latest_revision: str_field(data, "latest"),
        creator: str_field(data, "creator"),
        created_ms: data.get("created").and_then(Value::as_i64),
        is_current: bool_field(data, "isCurrent"),
        archived: bool_field(data, "archived"),
    }
}

/// Parses a `revisionCommitProgress` or `revisionCommitEnd` event into [`TransferProgress`].
#[must_use]
pub fn parse_commit_progress(tag: &str, data: &Value) -> TransferProgress {
    let count = data.get("count").unwrap_or(data);
    TransferProgress {
        files_done: u64_field(count, "fileCount"),
        files_total: u64_field(count, "fileTotal"),
        bytes_transferred: u64_field(count, "bytesTransferred"),
        bytes_total: u64_field(count, "bytesTotal"),
        stage_label: if tag == "revisionCommitEnd" { "Finalizing commit".to_owned() } else { "Chunking & hashing assets".to_owned() },
    }
}

/// Parses a `revisionInfoDelta` event into [`RevisionDeltaEntry`].
#[must_use]
pub fn parse_revision_delta(data: &Value) -> RevisionDeltaEntry {
    let from = str_field(data, "fromPath");
    let mut action = ChangeAction::from_lore_str(&str_field(data, "action"));
    if action == ChangeAction::Keep || bool_field(data, "flagModify") {
        action = ChangeAction::Modify;
    }
    RevisionDeltaEntry {
        path: str_field(data, "path"),
        from_path: (!from.is_empty()).then_some(from),
        size: u64_field(data, "size"),
        action,
        is_file: data.get("flagFile").and_then(Value::as_bool).unwrap_or(true),
    }
}

/// Parses lock query entries when present.
#[must_use]
pub fn parse_lock_entry(data: &Value) -> Option<FileLockEntry> {
    let path = str_field(data, "path");
    if path.is_empty() {
        return None;
    }
    Some(FileLockEntry { path, owner: first_nonempty(data, &["owner", "identity", "user"]), branch: first_nonempty(data, &["branchName", "branch"]) })
}

/// Parses link list entries when present.
#[must_use]
pub fn parse_link_entry(data: &Value) -> Option<RepoLinkEntry> {
    let mount_path = first_nonempty(data, &["path", "mountPath", "mount"]);
    if mount_path.is_empty() {
        return None;
    }
    Some(RepoLinkEntry {
        mount_path,
        target: first_nonempty(data, &["repository", "target", "url", "subpath"]),
        pinned_revision: first_nonempty(data, &["revision", "pin"]),
    })
}

/// Parses layer list entries when present.
#[must_use]
pub fn parse_layer_entry(data: &Value) -> Option<RepoLayerEntry> {
    let mount_path = first_nonempty(data, &["path", "mountPath", "mount"]);
    if mount_path.is_empty() {
        return None;
    }
    Some(RepoLayerEntry { mount_path, target: first_nonempty(data, &["target", "repository", "url"]) })
}

/// Parses repository instance entries when present.
#[must_use]
pub fn parse_instance_entry(data: &Value) -> Option<InstanceEntry> {
    let path = str_field(data, "path");
    if path.is_empty() {
        return None;
    }
    Some(InstanceEntry {
        id: first_nonempty(data, &["id", "instance"]),
        path,
        branch: first_nonempty(data, &["branchName", "branch"]),
        is_current: bool_field(data, "isCurrent") || bool_field(data, "current"),
    })
}

/// Accumulator associating streaming `metadata` events with the preceding `fileHistory` entry.
#[derive(Default)]
pub struct FileHistoryStreamBuilder {
    entries: Vec<FileHistoryEntry>,
}

impl FileHistoryStreamBuilder {
    pub fn push_header(&mut self, data: &Value) {
        self.entries.push(FileHistoryEntry {
            path: str_field(data, "path"),
            revision: str_field(data, "revision"),
            revision_number: u64_field(data, "revisionNumber"),
            action: ChangeAction::from_lore_str(&str_field(data, "action")),
            size: u64_field(data, "size"),
            author: String::new(),
            message: String::new(),
            timestamp_ms: None,
        });
    }

    pub fn apply_metadata(&mut self, data: &Value) {
        let Some(entry) = self.entries.last_mut() else {
            return;
        };
        let key = str_field(data, "key");
        let raw_val = data.get("value").and_then(|v| v.get("data"));
        match key.as_str() {
            "message" => {
                if let Some(s) = raw_val.and_then(Value::as_str) {
                    entry.message = s.to_owned();
                }
            }
            "committed-by" => {
                if let Some(s) = raw_val.and_then(Value::as_str) {
                    entry.author = s.to_owned();
                }
            }
            "created-by" => {
                if entry.author.is_empty()
                    && let Some(s) = raw_val.and_then(Value::as_str)
                {
                    entry.author = s.to_owned();
                }
            }
            "timestamp" => entry.timestamp_ms = raw_val.and_then(Value::as_i64),
            _ => {}
        }
    }

    #[must_use]
    pub fn finish(self) -> Vec<FileHistoryEntry> {
        self.entries
    }
}

/// Accumulator that associates streaming `metadata` events with the preceding revision header.
#[derive(Default)]
pub struct RevisionStreamBuilder {
    revisions: Vec<RevisionSummary>,
}

impl RevisionStreamBuilder {
    /// Starts a new revision entry from `revisionHistoryEntry`, `revisionInfo`, or `revisionCommitRevision`.
    pub fn push_revision_header(&mut self, data: &Value) {
        let mut parents = Vec::new();
        if let Some(arr) = data.get("parent").and_then(Value::as_array) {
            for item in arr {
                if let Some(hash) = item.as_str()
                    && !hash.is_empty()
                    && hash != ZERO_HASH
                {
                    parents.push(hash.to_owned());
                }
            }
        } else {
            for key in ["parent", "parentOther"] {
                let hash = str_field(data, key);
                if !hash.is_empty() && hash != ZERO_HASH {
                    parents.push(hash);
                }
            }
        }

        self.revisions.push(RevisionSummary {
            revision: str_field(data, "revision"),
            revision_number: u64_field(data, "revisionNumber"),
            parents,
            message: String::new(),
            author: String::new(),
            timestamp_ms: None,
            branch_id: str_field(data, "branch"),
            custom_metadata: BTreeMap::new(),
        });
    }

    /// Attaches a `metadata` event to the most recently started revision.
    pub fn apply_metadata(&mut self, data: &Value) {
        let Some(rev) = self.revisions.last_mut() else {
            return;
        };
        let key = str_field(data, "key");
        let val_obj = data.get("value");
        let val_tag = val_obj.and_then(|v| v.get("tagName")).and_then(Value::as_str).unwrap_or("");
        let raw_val = val_obj.and_then(|v| v.get("data"));

        match key.as_str() {
            "message" => {
                if let Some(s) = raw_val.and_then(Value::as_str) {
                    rev.message = s.to_owned();
                }
            }
            "committed-by" => {
                if let Some(s) = raw_val.and_then(Value::as_str) {
                    rev.author = s.to_owned();
                }
            }
            "created-by" => {
                if rev.author.is_empty()
                    && let Some(s) = raw_val.and_then(Value::as_str)
                {
                    rev.author = s.to_owned();
                }
            }
            "timestamp" => {
                rev.timestamp_ms = raw_val.and_then(Value::as_i64);
            }
            "branch" => {
                if let Some(s) = raw_val.and_then(Value::as_str) {
                    rev.branch_id = s.to_owned();
                }
            }
            other if !other.is_empty() => {
                let rendered = match raw_val {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Number(n)) => n.to_string(),
                    Some(Value::Bool(b)) => b.to_string(),
                    Some(other_val) => other_val.to_string(),
                    None => val_tag.to_owned(),
                };
                rev.custom_metadata.insert(other.to_owned(), rendered);
            }
            _ => {}
        }
    }

    /// Consumes the builder and returns all collected revisions.
    #[must_use]
    pub fn finish(self) -> Vec<RevisionSummary> {
        self.revisions
    }
}

fn first_nonempty(v: &Value, keys: &[&str]) -> String {
    for key in keys {
        let s = str_field(v, key);
        if !s.is_empty() {
            return s;
        }
    }
    String::new()
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_owned()
}

fn u64_field(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn bool_field(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_tracker_allows_trailing_offline_111_after_success() {
        let mut tracker = CompletionTracker::default();
        tracker.push(CompleteEvent { status: 0, error_code: 0, message: String::new() });
        tracker.push(CompleteEvent { status: 111, error_code: 111, message: "No remote configured".to_owned() });
        assert!(tracker.check_outcome().is_ok());
    }

    #[test]
    fn completion_tracker_rejects_primary_failure() {
        let mut tracker = CompletionTracker::default();
        tracker.push(CompleteEvent { status: 88, error_code: 88, message: "revision not found: 99".to_owned() });
        let err = tracker.check_outcome().expect_err("primary error must fail");
        assert!(err.contains("revision not found"));
    }

    #[test]
    fn parses_history_stream_with_custom_metadata() {
        let lines = [
            r#"{"tagName":"revisionHistoryEntry","data":{"revision":"30a195a91539e162cbabf1c694d3fdb676d87bf2ea6f747fb155a30ca38e2a4d","revisionNumber":2,"parent":["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","0000000000000000000000000000000000000000000000000000000000000000"]}}"#,
            r#"{"tagName":"metadata","data":{"key":"message","value":{"tagName":"string","data":"Apply CLAHE v2.1"}}}"#,
            r#"{"tagName":"metadata","data":{"key":"committed-by","value":{"tagName":"string","data":"researcher@lab"}}}"#,
            r#"{"tagName":"metadata","data":{"key":"timestamp","value":{"tagName":"numeric","data":1796206112909}}}"#,
            r#"{"tagName":"metadata","data":{"key":"psnr","value":{"tagName":"string","data":"34.2dB"}}}"#,
            r#"{"tagName":"metadata","data":{"key":"epoch","value":{"tagName":"numeric","data":40}}}"#,
        ];

        let mut builder = RevisionStreamBuilder::default();
        for line in lines {
            let ev = parse_ndjson_line(line).expect("valid ndjson");
            match ev.tag_name.as_str() {
                "revisionHistoryEntry" => builder.push_revision_header(&ev.data),
                "metadata" => builder.apply_metadata(&ev.data),
                _ => {}
            }
        }
        let revs = builder.finish();
        assert_eq!(revs.len(), 1);
        assert_eq!(revs[0].revision_number, 2);
        assert_eq!(revs[0].parents.len(), 1);
        assert_eq!(revs[0].message, "Apply CLAHE v2.1");
        assert_eq!(revs[0].author, "researcher@lab");
        assert_eq!(revs[0].custom_metadata.get("psnr").map(String::as_str), Some("34.2dB"));
        assert_eq!(revs[0].custom_metadata.get("epoch").map(String::as_str), Some("40"));
    }
}
