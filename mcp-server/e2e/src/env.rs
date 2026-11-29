use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Output, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use tempfile::TempDir;

use crate::bin_resolver::resolve_newton_binary;
use crate::mocks::MockServers;
use crate::pty::PtySession;

const AMBIENT_VARS_TO_STRIP: &[&str] = &[
    "NEWTON_AUTH_TOKEN",
    "NEWTON_CONFIG_DIR",
    "NEWTON_LMS_URL",
    "NEWTON_MESS_URL",
    "NEWTON_SUPABASE_URL",
    "NEWTON_SUPABASE_ANON_KEY",
    "NEWTON_SUPABASE_EDGE_URL",
    "NEWTON_JUDGE0_URL",
    "NEWTON_JEV_URL",
    "TYPESAFE_JEV_URL",
    "TYPESAFE_API_KEY",
    "NEWTON_GITHUB_RELEASES_URL",
    "NEWTON_PARENT_COURSE_HASH",
    "NEWTON_PROXY_SECRET",
    "NEWTON_USER_AGENT",
    "SUPABASE_URL",
    "SUPABASE_ANON_KEY",
    "XDG_CONFIG_HOME",
    "NO_COLOR",
];

pub struct TestEnv {
    _temp: TempDir,
    root: PathBuf,
    home: PathBuf,
    config: PathBuf,
    xdg: PathBuf,
    workdir: PathBuf,
    bin_path: Option<PathBuf>,
}

impl TestEnv {
    /// Creates an isolated environment with the compiled `newnewton` binary
    /// hardlinked (or copied) into `<temp>/bin/newnewton` so `current_exe()`
    /// cannot discover host `.env/auth.key` files.
    pub fn new() -> Result<Self> {
        let mut env = Self::new_without_binary()?;
        let src_bin = resolve_newton_binary()?;
        let bin_dir = env.root.join("bin");
        std::fs::create_dir_all(&bin_dir)?;
        let dst_bin = bin_dir.join(
            src_bin
                .file_name()
                .unwrap_or_else(|| std::ffi::OsStr::new("newnewton")),
        );
        if std::fs::hard_link(src_bin, &dst_bin).is_err() {
            std::fs::copy(src_bin, &dst_bin).with_context(|| {
                format!(
                    "Failed to copy {} to {}",
                    src_bin.display(),
                    dst_bin.display()
                )
            })?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&dst_bin)?.permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&dst_bin, perms)?;
        }
        env.bin_path = Some(dst_bin);
        Ok(env)
    }

    /// Creates an isolated temp environment without resolving/building `newnewton`.
    pub fn new_without_binary() -> Result<Self> {
        let temp = tempfile::Builder::new()
            .prefix("newnewton-e2e-")
            .tempdir()
            .context("Failed to create temp TestEnv")?;
        let root = temp.path().to_path_buf();
        let home = root.join("home");
        let config = root.join("config");
        let xdg = root.join("xdg");
        let workdir = root.join("workdir");
        std::fs::create_dir_all(&home)?;
        std::fs::create_dir_all(&config)?;
        std::fs::create_dir_all(&xdg)?;
        std::fs::create_dir_all(&workdir)?;

        Ok(Self {
            _temp: temp,
            root,
            home,
            config,
            xdg,
            workdir,
            bin_path: None,
        })
    }

    pub fn root_dir(&self) -> &Path {
        &self.root
    }

    pub fn home_dir(&self) -> &Path {
        &self.home
    }

    pub fn config_dir(&self) -> &Path {
        &self.config
    }

    pub fn xdg_dir(&self) -> &Path {
        &self.xdg
    }

    pub fn workdir(&self) -> &Path {
        &self.workdir
    }

    pub fn bin_path(&self) -> Result<&Path> {
        self.bin_path
            .as_deref()
            .context("TestEnv was created without binary")
    }

    pub fn auth_key_path(&self) -> PathBuf {
        self.config.join("auth.key")
    }

    pub fn home_auth_key_path(&self) -> PathBuf {
        self.home.join(".config").join("newton").join("auth.key")
    }

    pub fn write_auth_key(&self, token: &str) -> Result<()> {
        std::fs::create_dir_all(&self.config)?;
        std::fs::write(self.auth_key_path(), token)?;
        Ok(())
    }

    pub fn read_auth_key(&self) -> Result<String> {
        Ok(std::fs::read_to_string(self.auth_key_path())?)
    }

    #[cfg(unix)]
    pub fn auth_key_mode(&self) -> Result<u32> {
        use std::os::unix::fs::PermissionsExt;
        let meta = std::fs::metadata(self.auth_key_path())?;
        Ok(meta.permissions().mode() & 0o777)
    }

    #[cfg(unix)]
    pub fn home_auth_key_mode(&self) -> Result<u32> {
        use std::os::unix::fs::PermissionsExt;
        let meta = std::fs::metadata(self.home_auth_key_path())?;
        Ok(meta.permissions().mode() & 0o777)
    }

    pub fn write_home_auth_key(&self, token: &str) -> Result<()> {
        let p = self.home_auth_key_path();
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(p, token)?;
        Ok(())
    }

    pub fn settings_path(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    pub fn write_settings_json(&self, val: &Value) -> Result<()> {
        std::fs::create_dir_all(&self.config)?;
        std::fs::write(self.settings_path(), serde_json::to_string_pretty(val)?)?;
        Ok(())
    }

    pub fn read_settings_json(&self) -> Result<Value> {
        let raw = std::fs::read_to_string(self.settings_path())?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn cache_path(&self, filename: &str) -> PathBuf {
        self.config.join("cache").join(filename)
    }

    pub fn write_cache_file(&self, filename: &str, val: &Value) -> Result<()> {
        let p = self.cache_path(filename);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(p, serde_json::to_string_pretty(val)?)?;
        Ok(())
    }

    pub fn read_cache_file(&self, filename: &str) -> Result<Value> {
        let raw = std::fs::read_to_string(self.cache_path(filename))?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn cache_file_exists(&self, filename: &str) -> bool {
        self.cache_path(filename).exists()
    }

    pub fn cursor_mcp_json_path(&self) -> PathBuf {
        self.home.join(".cursor").join("mcp.json")
    }

    pub fn write_cursor_mcp_json(&self, content: &str) -> Result<()> {
        let p = self.cursor_mcp_json_path();
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(p, content)?;
        Ok(())
    }

    pub fn read_cursor_mcp_json(&self) -> Result<String> {
        Ok(std::fs::read_to_string(self.cursor_mcp_json_path())?)
    }

    pub fn cursor_mcp_bak_exists(&self) -> bool {
        self.home.join(".cursor").join("mcp.json.bak").exists()
    }

    pub fn write_workdir_file(&self, rel: &str, content: &str) -> Result<PathBuf> {
        let p = self.workdir.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&p, content)?;
        Ok(p)
    }

    /// Builds a sanitized `Command` pointing at the isolated binary & directories.
    pub fn build_command(&self, mocks: Option<&MockServers>) -> Result<Command> {
        let bin = self.bin_path()?;
        let mut cmd = Command::new(bin);
        self.configure_command(&mut cmd, mocks);
        Ok(cmd)
    }

    /// Applies full TestEnv isolation and optional mock server env vars to any `Command`.
    pub fn configure_command(&self, cmd: &mut Command, mocks: Option<&MockServers>) {
        cmd.current_dir(&self.workdir);
        for var in AMBIENT_VARS_TO_STRIP {
            cmd.env_remove(var);
        }
        cmd.env("HOME", &self.home);
        cmd.env("NEWTON_CONFIG_DIR", &self.config);
        cmd.env("XDG_CONFIG_HOME", &self.xdg);
        cmd.env("TZ", "UTC");

        if let Some(m) = mocks {
            cmd.env("NEWTON_LMS_URL", m.lms_url());
            cmd.env("NEWTON_MESS_URL", m.mess_url());
            cmd.env("NEWTON_JUDGE0_URL", m.judge0_url());
            cmd.env("NEWTON_JEV_URL", m.jev_url());
            cmd.env("TYPESAFE_JEV_URL", m.jev_url());
            cmd.env("NEWTON_SUPABASE_URL", m.supabase_url());
            cmd.env("SUPABASE_URL", m.supabase_url());
            cmd.env("NEWTON_SUPABASE_ANON_KEY", "e2e-anon-key");
            cmd.env("SUPABASE_ANON_KEY", "e2e-anon-key");
            cmd.env("NEWTON_SUPABASE_EDGE_URL", m.supabase_edge_url());
            cmd.env("NEWTON_GITHUB_RELEASES_URL", m.github_releases_url());
        }
    }

    pub fn run_cli(&self, mocks: Option<&MockServers>, args: &[&str]) -> Result<Output> {
        self.run_cli_with_env(mocks, args, &[])
    }

    pub fn run_cli_with_env(
        &self,
        mocks: Option<&MockServers>,
        args: &[&str],
        extra_env: &[(&str, &str)],
    ) -> Result<Output> {
        let mut cmd = self.build_command(mocks)?;
        cmd.args(args);
        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        for (k, v) in extra_env {
            cmd.env(k, v);
        }
        cmd.output()
            .with_context(|| format!("Failed running newnewton {:?}", args))
    }

    /// Runs CLI with `NEWTON_CONFIG_DIR` removed so `newnewton` resolves `$HOME/.config/newton`
    /// and updates `$HOME` MCP client configs inside the isolated `TestEnv` home directory.
    pub fn run_cli_without_config_dir(
        &self,
        mocks: Option<&MockServers>,
        args: &[&str],
    ) -> Result<Output> {
        let mut cmd = self.build_command(mocks)?;
        cmd.env_remove("NEWTON_CONFIG_DIR");
        cmd.args(args);
        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        cmd.output()
            .with_context(|| format!("Failed running newnewton {:?}", args))
    }

    pub fn spawn_mcp(
        &self,
        mocks: Option<&MockServers>,
        args: &[&str],
        extra_env: &[(&str, &str)],
    ) -> Result<McpSession> {
        let mut cmd = self.build_command(mocks)?;
        cmd.args(args);
        cmd.stdin(Stdio::piped());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        for (k, v) in extra_env {
            cmd.env(k, v);
        }
        McpSession::spawn(cmd)
    }

    pub fn spawn_pty(
        &self,
        mocks: Option<&MockServers>,
        args: &[&str],
        rows: u16,
        cols: u16,
    ) -> Result<PtySession> {
        let mut cmd = self.build_command(mocks)?;
        cmd.args(args);
        PtySession::spawn(cmd, rows, cols)
    }
}

pub struct McpSession {
    child: Child,
    stdin: Option<ChildStdin>,
    lines_rx: mpsc::Receiver<String>,
    stderr_buf: Arc<Mutex<String>>,
    exited: Option<ExitStatus>,
}

impl McpSession {
    pub fn spawn(mut cmd: Command) -> Result<Self> {
        let mut child = cmd.spawn().context("Failed to spawn MCP child process")?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().context("Missing piped stdout")?;
        let stderr = child.stderr.take().context("Missing piped stderr")?;

        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                match line {
                    Ok(l) => {
                        if tx.send(l).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        let stderr_buf = Arc::new(Mutex::new(String::new()));
        let stderr_clone = stderr_buf.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stderr);
            let mut s = String::new();
            let _ = reader.read_to_string(&mut s);
            *stderr_clone.lock().unwrap() = s;
        });

        Ok(Self {
            child,
            stdin,
            lines_rx: rx,
            stderr_buf,
            exited: None,
        })
    }

    pub fn send_raw(&mut self, raw: &str) -> Result<()> {
        let stdin = self.stdin.as_mut().context("MCP stdin already closed")?;
        stdin.write_all(raw.as_bytes())?;
        stdin.flush()?;
        Ok(())
    }

    pub fn send_json(&mut self, val: &Value) -> Result<()> {
        let line = format!("{}\n", serde_json::to_string(val)?);
        self.send_raw(&line)
    }

    pub fn close_stdin(&mut self) {
        self.stdin.take();
    }

    pub fn read_line_timeout(&self, timeout: Duration) -> Result<String> {
        match self.lines_rx.recv_timeout(timeout) {
            Ok(line) => Ok(line),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                bail!(
                    "Timed out after {:?} waiting for MCP stdout line. Stderr:\n{}",
                    timeout,
                    self.stderr()
                )
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                bail!(
                    "MCP stdout closed without sending a line. Stderr:\n{}",
                    self.stderr()
                )
            }
        }
    }

    pub fn read_json_timeout(&self, timeout: Duration) -> Result<Value> {
        let line = self.read_line_timeout(timeout)?;
        serde_json::from_str::<Value>(&line).with_context(|| {
            format!(
                "Non-JSON stdout pollution detected in MCP mode: {:?}\nStderr:\n{}",
                line,
                self.stderr()
            )
        })
    }

    pub fn try_read_line(&self, timeout: Duration) -> Option<String> {
        self.lines_rx.recv_timeout(timeout).ok()
    }

    pub fn request(
        &mut self,
        id: i64,
        method: &str,
        params: Option<Value>,
        timeout: Duration,
    ) -> Result<Value> {
        let mut msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method
        });
        if let Some(p) = params {
            msg["params"] = p;
        }
        self.send_json(&msg)?;
        self.read_json_timeout(timeout)
    }

    pub fn initialize_default(&mut self) -> Result<Value> {
        let resp = self.request(
            1,
            "initialize",
            Some(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "newnewton-e2e", "version": "0.1.0" }
            })),
            Duration::from_secs(5),
        )?;
        self.send_json(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }))?;
        Ok(resp)
    }

    pub fn call_tool(&mut self, id: i64, name: &str, arguments: Value) -> Result<Value> {
        self.request(
            id,
            "tools/call",
            Some(json!({
                "name": name,
                "arguments": arguments
            })),
            Duration::from_secs(15),
        )
    }

    pub fn stderr(&self) -> String {
        self.stderr_buf.lock().unwrap().clone()
    }

    pub fn wait_for_exit(&mut self, timeout: Duration) -> Result<ExitStatus> {
        if let Some(st) = self.exited {
            return Ok(st);
        }
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(st) = self.child.try_wait()? {
                self.exited = Some(st);
                return Ok(st);
            }
            if Instant::now() >= deadline {
                bail!(
                    "Timed out waiting for MCP exit. Stderr:\n{}",
                    self.stderr()
                );
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for McpSession {
    fn drop(&mut self) {
        self.stdin.take();
        if self.exited.is_none() {
            if let Ok(None) = self.child.try_wait() {
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }
    }
}
