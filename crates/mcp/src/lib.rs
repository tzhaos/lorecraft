//! Path-confined stdio MCP server for LoreCraft, built on `craft-mcp-server`.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::{Component, Path, PathBuf};

use craft_mcp_server::{Effect, Info, Server, Tools, object, string, text_result, tool};
use lorecraft_engine::{EngineCommand, IgnorePreset, LoreEngine};
use serde_json::{Value, json};
use thiserror::Error;

const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;

/// Mandatory read and write directory confinement roots (ArtCraft Rule 18).
#[derive(Clone, Debug)]
pub struct ConfinedRoots {
    read_root: PathBuf,
    write_root: PathBuf,
}

/// Errors returned when validating or confining automation paths.
#[derive(Debug, Error)]
pub enum ConfinementError {
    #[error("invalid automation root `{path}`: {reason}")]
    InvalidRoot { path: PathBuf, reason: String },
    #[error("path `{path}` is outside the allowed root `{root}`")]
    OutsideRoot { path: PathBuf, root: PathBuf },
    #[error("path resolution failed: {0}")]
    Io(#[from] std::io::Error),
}

impl ConfinedRoots {
    /// Creates verified canonical confinement roots. Both roots must exist and be directories.
    pub fn new(read_root: &Path, write_root: &Path) -> Result<Self, ConfinementError> {
        Ok(Self { read_root: canonical_dir(read_root)?, write_root: canonical_dir(write_root)? })
    }

    /// Resolves and verifies that an existing path lies within `read_root`.
    pub fn resolve_read(&self, candidate: &Path) -> Result<PathBuf, ConfinementError> {
        let joined = if candidate.is_absolute() { candidate.to_path_buf() } else { self.read_root.join(candidate) };
        let canonical = std::fs::canonicalize(&joined)?;
        if !canonical.starts_with(&self.read_root) {
            return Err(ConfinementError::OutsideRoot { path: canonical, root: self.read_root.clone() });
        }
        Ok(canonical)
    }

    /// Resolves and verifies that a target path lies within `write_root`.
    pub fn resolve_write(&self, candidate: &Path) -> Result<PathBuf, ConfinementError> {
        let joined = if candidate.is_absolute() { candidate.to_path_buf() } else { self.write_root.join(candidate) };
        let normalized = normalize_lexical(&joined);
        let parent = normalized.parent().ok_or_else(|| ConfinementError::OutsideRoot { path: normalized.clone(), root: self.write_root.clone() })?;
        let canonical_parent = std::fs::canonicalize(parent)?;
        if !canonical_parent.starts_with(&self.write_root) {
            return Err(ConfinementError::OutsideRoot { path: canonical_parent, root: self.write_root.clone() });
        }
        let name = normalized.file_name().ok_or_else(|| ConfinementError::OutsideRoot { path: normalized.clone(), root: self.write_root.clone() })?;
        Ok(canonical_parent.join(name))
    }
}

fn canonical_dir(path: &Path) -> Result<PathBuf, ConfinementError> {
    let canonical = std::fs::canonicalize(path).map_err(|err| ConfinementError::InvalidRoot { path: path.to_path_buf(), reason: err.to_string() })?;
    if !canonical.is_dir() {
        return Err(ConfinementError::InvalidRoot { path: canonical, reason: "not a directory".to_owned() });
    }
    Ok(canonical)
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                let _ = out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// LoreCraft MCP tool provider backed by [`LoreEngine`] and [`ConfinedRoots`].
pub struct LoreCraftTools {
    engine: LoreEngine,
    roots: ConfinedRoots,
}

impl LoreCraftTools {
    /// Creates a new MCP tool handler bound to `roots`.
    #[must_use]
    pub fn new(roots: ConfinedRoots) -> Self {
        Self { engine: LoreEngine::default(), roots }
    }

    fn open_confined_read(&mut self, args: &Value) -> Result<(), String> {
        let Some(repo) = args.get("repo").and_then(Value::as_str) else {
            return Err("missing string argument `repo`".to_owned());
        };
        let resolved = self.roots.resolve_read(Path::new(repo)).map_err(|e| e.to_string())?;
        self.engine.execute(EngineCommand::OpenRepo(resolved)).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn open_confined_write(&mut self, args: &Value) -> Result<(), String> {
        let Some(repo) = args.get("repo").and_then(Value::as_str) else {
            return Err("missing string argument `repo`".to_owned());
        };
        let resolved = self.roots.resolve_write(Path::new(repo)).map_err(|e| e.to_string())?;
        self.engine.execute(EngineCommand::OpenRepo(resolved)).map_err(|e| e.to_string())?;
        Ok(())
    }
}

impl Tools for LoreCraftTools {
    fn instructions(&self) -> String {
        "LoreCraft headless Lore VCS MCP server. Repository reads and writes are strictly confined to the configured roots.".to_owned()
    }

    fn list(&mut self) -> Vec<Value> {
        vec![
            tool(
                "lore_status",
                "Lore Status",
                "Inspect working-tree status, folder summaries, and branch head inside read root.",
                object(json!({ "repo": string("Repository directory path") }), &["repo"]),
                Effect::ReadOnly,
            ),
            tool(
                "lore_history",
                "Lore History",
                "List recent Lore revisions and custom metadata inside read root.",
                object(json!({ "repo": string("Repository directory path") }), &["repo"]),
                Effect::ReadOnly,
            ),
            tool(
                "lore_revision_info",
                "Lore Revision Info",
                "Inspect changed file deltas and metadata for a specific revision inside read root.",
                object(
                    json!({
                        "repo": string("Repository directory path"),
                        "revision": string("Revision number or hash"),
                    }),
                    &["repo", "revision"],
                ),
                Effect::ReadOnly,
            ),
            tool(
                "lore_branches",
                "Lore Branches",
                "List local branches of a Lore repository inside read root.",
                object(json!({ "repo": string("Repository directory path") }), &["repo"]),
                Effect::ReadOnly,
            ),
            tool(
                "lore_storage_stats",
                "Lore Storage Stats",
                "Inspect local FastCDC store size, working tree size, and deduplication savings.",
                object(json!({ "repo": string("Repository directory path") }), &["repo"]),
                Effect::ReadOnly,
            ),
            tool(
                "lore_verify",
                "Lore Verify",
                "Verify BLAKE3 tree and fragment integrity of a Lore repository.",
                object(json!({ "repo": string("Repository directory path") }), &["repo"]),
                Effect::ReadOnly,
            ),
            tool(
                "lore_create_repo",
                "Create Offline Lore Repo",
                "Create a local offline Lore repository inside write root.",
                object(
                    json!({
                        "dir": string("Target directory path"),
                        "name": string("Logical repository name"),
                        "identity": string("Local commit identity (e.g. researcher@lab)"),
                    }),
                    &["dir", "name", "identity"],
                ),
                Effect::Files,
            ),
            tool(
                "lore_commit",
                "Lore Commit",
                "Commit staged changes inside write root.",
                object(
                    json!({
                        "repo": string("Repository directory path"),
                        "message": string("Commit message"),
                    }),
                    &["repo", "message"],
                ),
                Effect::Files,
            ),
        ]
    }

    fn call(&mut self, name: &str, args: &Value) -> Value {
        match name {
            "lore_status" => match self.open_confined_read(args) {
                Ok(()) => text_result(
                    json!({
                        "branch": self.engine.head.branch_name,
                        "revision_number": self.engine.head.revision_number,
                        "is_merging": self.engine.head.is_merging(),
                        "entries": self.engine.status_entries,
                    })
                    .to_string(),
                    false,
                ),
                Err(err) => text_result(err, true),
            },
            "lore_history" => match self.open_confined_read(args) {
                Ok(()) => text_result(json!({ "revisions": self.engine.history }).to_string(), false),
                Err(err) => text_result(err, true),
            },
            "lore_revision_info" => match self.open_confined_read(args) {
                Ok(()) => {
                    let Some(rev) = args.get("revision").and_then(Value::as_str) else {
                        return text_result("missing string argument `revision`", true);
                    };
                    match self.engine.execute(EngineCommand::InspectRevision(rev.to_owned())) {
                        Ok(_) => text_result(json!({ "detail": self.engine.active_revision_detail }).to_string(), false),
                        Err(err) => text_result(err.to_string(), true),
                    }
                }
                Err(err) => text_result(err, true),
            },
            "lore_branches" => match self.open_confined_read(args) {
                Ok(()) => text_result(json!({ "branches": self.engine.branches }).to_string(), false),
                Err(err) => text_result(err, true),
            },
            "lore_storage_stats" => match self.open_confined_read(args) {
                Ok(()) => match self.engine.execute(EngineCommand::RefreshStorageAndIgnore) {
                    Ok(_) => text_result(json!({ "storage": self.engine.storage_stats }).to_string(), false),
                    Err(err) => text_result(err.to_string(), true),
                },
                Err(err) => text_result(err, true),
            },
            "lore_verify" => match self.open_confined_read(args) {
                Ok(()) => match self.engine.execute(EngineCommand::RunVerify) {
                    Ok(out) => text_result(json!({ "summary": out.summary, "report": out.maintenance }).to_string(), false),
                    Err(err) => text_result(err.to_string(), true),
                },
                Err(err) => text_result(err, true),
            },
            "lore_create_repo" => {
                let (Some(dir), Some(repo_name), Some(identity)) =
                    (args.get("dir").and_then(Value::as_str), args.get("name").and_then(Value::as_str), args.get("identity").and_then(Value::as_str))
                else {
                    return text_result("missing required arguments `dir`, `name`, `identity`", true);
                };
                match self.roots.resolve_write(Path::new(dir)) {
                    Ok(target_dir) => match self.engine.execute(EngineCommand::CreateOfflineRepo {
                        target_dir,
                        repo_name: repo_name.to_owned(),
                        identity: identity.to_owned(),
                        preset: IgnorePreset::AcademicDataset,
                    }) {
                        Ok(out) => text_result(json!({ "summary": out.summary }).to_string(), false),
                        Err(err) => text_result(err.to_string(), true),
                    },
                    Err(err) => text_result(err.to_string(), true),
                }
            }
            "lore_commit" => match self.open_confined_write(args) {
                Ok(()) => {
                    let Some(message) = args.get("message").and_then(Value::as_str) else {
                        return text_result("missing string argument `message`", true);
                    };
                    match self.engine.execute(EngineCommand::Commit { message: message.to_owned(), metadata: BTreeMap::new(), amend: false }) {
                        Ok(out) => text_result(json!({ "summary": out.summary, "result": out.commit_result }).to_string(), false),
                        Err(err) => text_result(err.to_string(), true),
                    }
                }
                Err(err) => text_result(err, true),
            },
            other => text_result(format!("unknown tool `{other}`"), true),
        }
    }
}

/// Runs the LoreCraft MCP JSON-RPC 2.0 server over `input` / `output` until EOF.
pub fn serve_stdio(roots: ConfinedRoots, input: impl BufRead, output: impl Write) -> std::io::Result<()> {
    let info = Info { name: "lorecraft", title: "LoreCraft", version: env!("CARGO_PKG_VERSION"), max_line: MAX_LINE_BYTES };
    let mut server = Server::new(info, LoreCraftTools::new(roots));
    server.serve(input, output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_escape_outside_confined_roots() {
        let root_a = tempfile::tempdir().expect("root a");
        let root_b = tempfile::tempdir().expect("root b");
        let roots = ConfinedRoots::new(root_a.path(), root_a.path()).expect("roots");
        let secret = root_b.path().join("outside.txt");
        std::fs::write(&secret, "secret").expect("write");
        assert!(roots.resolve_read(&secret).is_err());
        assert!(roots.resolve_write(&root_b.path().join("new_repo")).is_err());
    }
}
