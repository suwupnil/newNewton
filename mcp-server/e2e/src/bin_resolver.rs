use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

static RESOLVED_BIN: OnceLock<PathBuf> = OnceLock::new();
static BUILD_LOCK: Mutex<()> = Mutex::new(());

/// Resolves the compiled `newnewton` binary once per test process.
/// Uses `NEWTON_BIN` if set and valid; otherwise runs `cargo build --bin newnewton`
/// on the parent `mcp-server/` crate (never touching its Cargo.toml or Cargo.lock).
pub fn resolve_newton_binary() -> Result<&'static Path> {
    if let Some(p) = RESOLVED_BIN.get() {
        return Ok(p.as_path());
    }

    let _guard = BUILD_LOCK.lock().unwrap();
    if let Some(p) = RESOLVED_BIN.get() {
        return Ok(p.as_path());
    }

    let path = if let Some(override_bin) = std::env::var_os("NEWTON_BIN") {
        let p = PathBuf::from(override_bin);
        if !p.exists() {
            bail!("NEWTON_BIN points to non-existent path: {}", p.display());
        }
        p
    } else {
        let e2e_manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mcp_dir = e2e_manifest_dir
            .parent()
            .context("mcp-server/e2e has no parent directory")?;
        let cargo_toml = mcp_dir.join("Cargo.toml");
        if !cargo_toml.exists() {
            bail!("Expected mcp-server Cargo.toml at {}", cargo_toml.display());
        }

        let status = Command::new("cargo")
            .arg("build")
            .arg("--manifest-path")
            .arg(&cargo_toml)
            .arg("--bin")
            .arg("newnewton")
            .status()
            .context("Failed to execute cargo build for newnewton")?;
        if !status.success() {
            bail!("cargo build --bin newnewton failed with status {}", status);
        }

        let target_dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| mcp_dir.join("target"));
        let bin = target_dir.join("debug").join(bin_filename());
        if !bin.exists() {
            bail!("Built binary not found at {}", bin.display());
        }
        bin
    };

    let _ = RESOLVED_BIN.set(path);
    Ok(RESOLVED_BIN.get().unwrap().as_path())
}

fn bin_filename() -> &'static str {
    if cfg!(windows) {
        "newnewton.exe"
    } else {
        "newnewton"
    }
}
