use anyhow::{bail, Context, Result};
use std::os::unix::io::RawFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus};
use std::ptr;
use std::time::{Duration, Instant};

pub struct PtySession {
    child: Child,
    master_fd: RawFd,
    raw_buf: Vec<u8>,
    exited: Option<ExitStatus>,
}

impl PtySession {
    pub fn spawn(mut cmd: Command, rows: u16, cols: u16) -> Result<Self> {
        let mut master: RawFd = -1;
        let mut slave: RawFd = -1;
        let mut ws = libc::winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };

        let rc = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut ws,
            )
        };
        if rc != 0 {
            bail!(
                "openpty failed: {}",
                std::io::Error::last_os_error()
            );
        }

        // Ensure TERM is set for Crossterm/Ratatui
        let has_term = cmd
            .get_envs()
            .any(|(k, v)| k == "TERM" && v.is_some());
        if !has_term {
            cmd.env("TERM", "xterm-256color");
        }

        unsafe {
            cmd.pre_exec(move || {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::ioctl(slave, libc::TIOCSCTTY as _, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::dup2(slave, 0) == -1
                    || libc::dup2(slave, 1) == -1
                    || libc::dup2(slave, 2) == -1
                {
                    return Err(std::io::Error::last_os_error());
                }
                if slave > 2 {
                    libc::close(slave);
                }
                libc::close(master);
                Ok(())
            });
        }

        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                unsafe {
                    libc::close(slave);
                    libc::close(master);
                }
                return Err(e).context("Failed to spawn command in PTY");
            }
        };

        unsafe {
            libc::close(slave);
            let flags = libc::fcntl(master, libc::F_GETFL);
            if flags != -1 {
                libc::fcntl(master, libc::F_SETFL, flags | libc::O_NONBLOCK);
            }
        }

        Ok(Self {
            child,
            master_fd: master,
            raw_buf: Vec::new(),
            exited: None,
        })
    }

    pub fn write_all(&mut self, bytes: &[u8]) -> Result<()> {
        let mut offset = 0;
        let deadline = Instant::now() + Duration::from_secs(5);
        while offset < bytes.len() {
            let n = unsafe {
                libc::write(
                    self.master_fd,
                    bytes[offset..].as_ptr() as *const libc::c_void,
                    bytes.len() - offset,
                )
            };
            if n > 0 {
                offset += n as usize;
            } else {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::WouldBlock
                    || err.kind() == std::io::ErrorKind::Interrupted
                {
                    if Instant::now() >= deadline {
                        bail!("Timed out writing to PTY");
                    }
                    std::thread::sleep(Duration::from_millis(10));
                } else {
                    return Err(err).context("Failed writing to PTY master");
                }
            }
        }
        Ok(())
    }

    pub fn resize(&self, rows: u16, cols: u16) -> Result<()> {
        let ws = libc::winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        let rc = unsafe { libc::ioctl(self.master_fd, libc::TIOCSWINSZ as _, &ws) };
        if rc == -1 {
            bail!(
                "TIOCSWINSZ resize failed: {}",
                std::io::Error::last_os_error()
            );
        }
        Ok(())
    }

    pub fn drain_available(&mut self) {
        let mut buf = [0u8; 8192];
        loop {
            let n = unsafe {
                libc::read(
                    self.master_fd,
                    buf.as_mut_ptr() as *mut libc::c_void,
                    buf.len(),
                )
            };
            if n > 0 {
                self.raw_buf.extend_from_slice(&buf[..n as usize]);
            } else {
                break;
            }
        }
    }

    fn poll_once(&mut self, timeout_ms: i32) {
        let mut pfd = libc::pollfd {
            fd: self.master_fd,
            events: libc::POLLIN,
            revents: 0,
        };
        unsafe {
            libc::poll(&mut pfd, 1, timeout_ms);
        }
        self.drain_available();
    }

    pub fn raw_len(&self) -> usize {
        self.raw_buf.len()
    }

    pub fn stripped_output_since(&self, offset: usize) -> String {
        let start = offset.min(self.raw_buf.len());
        strip_ansi(&String::from_utf8_lossy(&self.raw_buf[start..]))
    }

    pub fn wait_for_any_text_after(
        &mut self,
        offset: usize,
        needles: &[&str],
        timeout: Duration,
    ) -> Result<String> {
        let deadline = Instant::now() + timeout;
        loop {
            self.drain_available();
            let delta = self.stripped_output_since(offset);
            if needles.iter().any(|n| delta.contains(n)) {
                return Ok(delta);
            }
            if let Ok(Some(status)) = self.child.try_wait() {
                self.exited = Some(status);
                self.drain_available();
                let delta = self.stripped_output_since(offset);
                if needles.iter().any(|n| delta.contains(n)) {
                    return Ok(delta);
                }
                bail!(
                    "PTY process exited ({}) before producing any of {:?} after offset {}. Delta:\n{}",
                    status,
                    needles,
                    offset,
                    delta
                );
            }
            if Instant::now() >= deadline {
                bail!(
                    "Timed out after {:?} waiting for any of {:?} after offset {}. Delta:\n{}",
                    timeout,
                    needles,
                    offset,
                    delta
                );
            }
            self.poll_once(40);
        }
    }

    pub fn wait_for_text(&mut self, needle: &str, timeout: Duration) -> Result<String> {
        let deadline = Instant::now() + timeout;
        loop {
            self.drain_available();
            let stripped = self.stripped_output();
            if stripped.contains(needle) {
                return Ok(stripped);
            }
            if let Ok(Some(status)) = self.child.try_wait() {
                self.exited = Some(status);
                self.drain_available();
                let stripped = self.stripped_output();
                if stripped.contains(needle) {
                    return Ok(stripped);
                }
                bail!(
                    "PTY process exited ({}) before producing text {:?}. Captured stripped output:\n{}",
                    status,
                    needle,
                    stripped
                );
            }
            if Instant::now() >= deadline {
                bail!(
                    "Timed out after {:?} waiting for PTY text {:?}. Captured stripped output:\n{}",
                    timeout,
                    needle,
                    stripped
                );
            }
            self.poll_once(40);
        }
    }

    pub fn wait_for_exit(&mut self, timeout: Duration) -> Result<ExitStatus> {
        if let Some(st) = self.exited {
            self.drain_available();
            return Ok(st);
        }
        let deadline = Instant::now() + timeout;
        loop {
            self.drain_available();
            if let Some(st) = self.child.try_wait()? {
                self.exited = Some(st);
                std::thread::sleep(Duration::from_millis(20));
                self.drain_available();
                return Ok(st);
            }
            if Instant::now() >= deadline {
                bail!(
                    "Timed out after {:?} waiting for PTY process exit. Captured stripped output:\n{}",
                    timeout,
                    self.stripped_output()
                );
            }
            self.poll_once(40);
        }
    }

    pub fn raw_output(&self) -> String {
        String::from_utf8_lossy(&self.raw_buf).to_string()
    }

    pub fn stripped_output(&self) -> String {
        strip_ansi(&self.raw_output())
    }

    pub fn has_alt_screen_enter(&self) -> bool {
        self.raw_output().contains("\x1b[?1049h")
    }

    pub fn has_alt_screen_exit(&self) -> bool {
        self.raw_output().contains("\x1b[?1049l")
    }

    pub fn has_cursor_show(&self) -> bool {
        self.raw_output().contains("\x1b[?25h")
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        if self.exited.is_none() {
            if let Ok(None) = self.child.try_wait() {
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }
        if self.master_fd >= 0 {
            unsafe {
                libc::close(self.master_fd);
            }
            self.master_fd = -1;
        }
    }
}

pub fn strip_ansi(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b {
            if i + 1 >= bytes.len() {
                break;
            }
            match bytes[i + 1] {
                b'[' => {
                    // CSI sequence: ESC [ ... final byte 0x40..=0x7E
                    i += 2;
                    while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                        i += 1;
                    }
                    if i < bytes.len() {
                        i += 1;
                    }
                }
                b']' => {
                    // OSC sequence: ESC ] ... (BEL or ESC \)
                    i += 2;
                    while i < bytes.len() {
                        if bytes[i] == 0x07 {
                            i += 1;
                            break;
                        }
                        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                            i += 2;
                            break;
                        }
                        i += 1;
                    }
                }
                b'(' | b')' | b'*' | b'+' => {
                    i = (i + 3).min(bytes.len());
                }
                _ => {
                    i += 2;
                }
            }
        } else if bytes[i] == b'\r' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                out.push(b'\n');
                i += 2;
            } else {
                out.push(b' ');
                i += 1;
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).to_string()
}
