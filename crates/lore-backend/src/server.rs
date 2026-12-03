//! Managed local `loreserver` daemon lifecycle controller (127.0.0.1) for local Shared Store, Locks, and VFS workflows.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::types::LocalServerStatus;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Manages an optional local `loreserver` child process on loopback.
pub struct LocalServerManager {
    child: Option<Child>,
    address: String,
    data_dir: PathBuf,
    last_message: String,
}

impl Default for LocalServerManager {
    fn default() -> Self {
        let data_dir = std::env::temp_dir().join("lorecraft-local-server");
        Self { child: None, address: "http://127.0.0.1:41337".to_owned(), data_dir, last_message: "Stopped (pure offline mode active)".to_owned() }
    }
}

impl Drop for LocalServerManager {
    fn drop(&mut self) {
        self.stop();
    }
}

impl LocalServerManager {
    /// Returns the live status of the managed `loreserver` process, polling exit status cleanly.
    pub fn status(&mut self) -> LocalServerStatus {
        let mut pid = None;
        let mut running = false;
        if let Some(child) = self.child.as_mut() {
            match child.try_wait() {
                Ok(None) => {
                    running = true;
                    pid = Some(child.id());
                }
                Ok(Some(code)) => {
                    self.last_message = format!("loreserver exited ({code})");
                    self.child = None;
                }
                Err(err) => {
                    self.last_message = format!("loreserver poll error: {err}");
                    self.child = None;
                }
            }
        }
        LocalServerStatus { running, pid, address: self.address.clone(), data_dir: self.data_dir.clone(), last_message: self.last_message.clone() }
    }

    /// Starts `loreserver` bound to a local config directory.
    pub fn start(&mut self, loreserver_bin: &Path, data_dir: &Path) -> Result<LocalServerStatus, String> {
        if self.status().running {
            return Ok(self.status());
        }
        std::fs::create_dir_all(data_dir).map_err(|e| format!("failed to create server data dir: {e}"))?;
        let mut cmd = Command::new(loreserver_bin);
        cmd.current_dir(data_dir).arg("--env").arg("local").stdout(Stdio::null()).stderr(Stdio::null());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let child = cmd.spawn().map_err(|e| format!("failed to spawn loreserver: {e}"))?;
        let pid = child.id();
        self.data_dir = data_dir.to_path_buf();
        self.child = Some(child);
        self.last_message = format!("Running locally (PID {pid})");
        Ok(self.status())
    }

    /// Cleanly terminates the managed `loreserver` process if running.
    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
            self.last_message = "Stopped by user".to_owned();
        }
    }
}
