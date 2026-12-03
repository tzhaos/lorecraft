//! Headless CLI and path-confined MCP server entrypoint for LoreCraft.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::io::{self, BufReader};
use std::path::PathBuf;
use std::process::ExitCode;

use lorecraft_engine::{EngineCommand, IgnorePreset, LoreEngine};
use lorecraft_mcp::{ConfinedRoots, serve_stdio};

fn print_usage() {
    eprintln!(
        "Usage:\n  \
         lorecraft-cli env\n  \
         lorecraft-cli status <repo_dir> [--scan]\n  \
         lorecraft-cli history <repo_dir>\n  \
         lorecraft-cli verify <repo_dir>\n  \
         lorecraft-cli create <target_dir> <name> <identity>\n  \
         lorecraft-cli mcp --automation-read-root <dir> --automation-write-root <dir>"
    );
}

fn parse_mcp_roots(args: &[String]) -> Result<ConfinedRoots, String> {
    let mut read_root: Option<PathBuf> = None;
    let mut write_root: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args.get(i).map(String::as_str) {
            Some("--automation-read-root") => {
                let value = args.get(i + 1).ok_or_else(|| "missing value for --automation-read-root".to_owned())?;
                read_root = Some(PathBuf::from(value));
                i += 2;
            }
            Some("--automation-write-root") => {
                let value = args.get(i + 1).ok_or_else(|| "missing value for --automation-write-root".to_owned())?;
                write_root = Some(PathBuf::from(value));
                i += 2;
            }
            Some(other) => return Err(format!("unknown mcp flag `{other}`")),
            None => break,
        }
    }
    let read = read_root.ok_or_else(|| "refusing to start mcp: --automation-read-root is required".to_owned())?;
    let write = write_root.ok_or_else(|| "refusing to start mcp: --automation-write-root is required".to_owned())?;
    ConfinedRoots::new(&read, &write).map_err(|err| err.to_string())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        return ExitCode::FAILURE;
    };

    let mut engine = LoreEngine::default();
    match cmd {
        "env" => {
            println!("{}", serde_json::json!(engine.env_status));
            ExitCode::SUCCESS
        }
        "status" => {
            let Some(dir) = args.get(1) else {
                print_usage();
                return ExitCode::FAILURE;
            };
            let full_scan = args.iter().any(|a| a == "--scan");
            if let Err(err) = engine.execute(EngineCommand::OpenRepo(PathBuf::from(dir))) {
                eprintln!("error: {err}");
                return ExitCode::FAILURE;
            }
            if full_scan && let Err(err) = engine.execute(EngineCommand::RefreshStatus { full_scan: true }) {
                eprintln!("error: {err}");
                return ExitCode::FAILURE;
            }
            println!("{}", serde_json::json!({ "head": engine.head, "entries": engine.status_entries }));
            ExitCode::SUCCESS
        }
        "history" => {
            let Some(dir) = args.get(1) else {
                print_usage();
                return ExitCode::FAILURE;
            };
            if let Err(err) = engine.execute(EngineCommand::OpenRepo(PathBuf::from(dir))) {
                eprintln!("error: {err}");
                return ExitCode::FAILURE;
            }
            println!("{}", serde_json::json!({ "revisions": engine.history }));
            ExitCode::SUCCESS
        }
        "verify" => {
            let Some(dir) = args.get(1) else {
                print_usage();
                return ExitCode::FAILURE;
            };
            if let Err(err) = engine.execute(EngineCommand::OpenRepo(PathBuf::from(dir))) {
                eprintln!("error: {err}");
                return ExitCode::FAILURE;
            }
            match engine.execute(EngineCommand::RunVerify) {
                Ok(out) => {
                    println!("{}", serde_json::json!(out));
                    if out.maintenance.is_some_and(|m| m.succeeded) { ExitCode::SUCCESS } else { ExitCode::FAILURE }
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        "create" => {
            let (Some(dir), Some(name), Some(identity)) = (args.get(1), args.get(2), args.get(3)) else {
                print_usage();
                return ExitCode::FAILURE;
            };
            match engine.execute(EngineCommand::CreateOfflineRepo {
                target_dir: PathBuf::from(dir),
                repo_name: name.clone(),
                identity: identity.clone(),
                preset: IgnorePreset::AcademicDataset,
            }) {
                Ok(out) => {
                    println!("{}", serde_json::json!(out));
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        "mcp" => match parse_mcp_roots(&args[1..]) {
            Ok(roots) => {
                let stdin = io::stdin();
                let stdout = io::stdout();
                if let Err(err) = serve_stdio(roots, BufReader::new(stdin.lock()), stdout.lock()) {
                    eprintln!("mcp error: {err}");
                    return ExitCode::FAILURE;
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        },
        _ => {
            print_usage();
            ExitCode::FAILURE
        }
    }
}
