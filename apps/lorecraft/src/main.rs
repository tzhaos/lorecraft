//! LoreCraft native desktop entrypoint.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::path::PathBuf;
use std::process::ExitCode;

use lorecraft_ui_egui::{LaunchOptions, run_native_app};

fn main() -> ExitCode {
    let raw_args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if let Some(res) = lorecraft_ui_egui::updater::try_finish_self_update(&raw_args) {
        return match res {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("LoreCraft self-update helper failed: {err}");
                ExitCode::FAILURE
            }
        };
    }

    let initial_repo = raw_args.iter().skip(1).find(|a| !a.to_string_lossy().starts_with('-')).map(PathBuf::from);

    let options = LaunchOptions { initial_repo, isolated: false };
    if let Err(error) = run_native_app(options) {
        eprintln!("LoreCraft failed to start: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
