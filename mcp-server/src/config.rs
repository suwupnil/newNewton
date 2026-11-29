use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use crate::generated_specs;

pub const DEFAULT_JUDGE0_URL: &str = "https://judge0-public.newtonschool.co";
pub const DEFAULT_JEV_URL: &str = "https://api.typesafe.ai/v1/systemone";
pub const DEFAULT_GITHUB_RELEASES_URL: &str =
    "https://api.github.com/repos/suwupnil/newton-enhancer/releases?per_page=1";
pub const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn strip_bearer_prefix(s: &str) -> &str {
    let trimmed = s.trim();
    if trimmed.eq_ignore_ascii_case("bearer") {
        return "";
    }
    if trimmed.len() > 6 && trimmed.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("bearer")) {
        let rest = &trimmed[6..];
        if rest.starts_with(char::is_whitespace) {
            return rest.trim();
        }
    }
    trimmed
}

fn malformed_token_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?i)(?:^|[\s,{;])['"]?(?:auth_?token|access_?token|token)['"]?\s*:\s*(?:bearer[ \t]+)?(?:"((?:\\.|[^"\\])*)"|'((?:\\.|[^'\\])*)'|((?:bearer[ \t]+)?[^'"}\s,]+))"#,
        )
        .expect("valid token fallback regex")
    })
}

fn unescape_kv_string(raw: &str, double_quoted: bool) -> String {
    if double_quoted {
        if let Ok(parsed) = serde_json::from_str::<String>(&format!("\"{}\"", raw)) {
            return parsed;
        }
    }
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                match next {
                    '\\' | '"' | '\'' => out.push(next),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => {
                        out.push('\\');
                        out.push(other);
                    }
                }
            } else {
                out.push('\\');
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn unwrap_token_from_value(val: &Value, depth: usize) -> Option<String> {
    if depth == 0 {
        return None;
    }
    match val {
        Value::String(inner) => Some(inner.clone()),
        Value::Object(map) => {
            const KEYS: [&str; 4] = ["token", "access_token", "authToken", "auth_token"];
            for key in KEYS {
                if let Some(nested) = map.get(key) {
                    if let Some(extracted) = unwrap_token_from_value(nested, depth - 1) {
                        return Some(extracted);
                    }
                }
            }
            for key in KEYS {
                for (actual_key, nested) in map {
                    if actual_key != key && actual_key.eq_ignore_ascii_case(key) {
                        if let Some(extracted) = unwrap_token_from_value(nested, depth - 1) {
                            return Some(extracted);
                        }
                    }
                }
            }
            None
        }
        _ => None,
    }
}

/// Normalizes a raw Newton auth token from user input, browser storage, JSON blobs, or Bearer headers.
/// Mirrors `extension/src/quiz-client.js` & `macos/newNewton/.../PortalDataManager.swift`:
/// trims whitespace/quotes, unwraps nested/stringified JSON (`token`, `access_token`, `authToken`,
/// `auth_token`), strips case-insensitive `Bearer ` prefixes, and handles malformed key-value snippets.
pub fn extract_clean_auth_token(raw: &str) -> String {
    extract_clean_auth_token_depth(raw, 8)
}

fn extract_clean_auth_token_depth(raw: &str, depth: usize) -> String {
    if depth == 0 {
        return String::new();
    }
    let mut s = raw.trim().to_string();

    for _ in 0..8 {
        s = s.trim().to_string();
        if s.is_empty() || s.eq_ignore_ascii_case("null") || s.eq_ignore_ascii_case("undefined") {
            return String::new();
        }

        let before = s.clone();

        let without_bearer = strip_bearer_prefix(&s);
        if without_bearer.len() != s.len() {
            s = without_bearer.to_string();
            continue;
        }

        if let Ok(val) = serde_json::from_str::<Value>(&s) {
            match val {
                Value::String(_) | Value::Object(_) => match unwrap_token_from_value(&val, 8) {
                    Some(inner) => {
                        s = inner;
                        continue;
                    }
                    None => return String::new(),
                },
                Value::Null | Value::Bool(_) | Value::Array(_) => return String::new(),
                Value::Number(_) => break,
            }
        }

        if s.len() >= 2
            && ((s.starts_with('"') && s.ends_with('"'))
                || (s.starts_with('\'') && s.ends_with('\'')))
        {
            s = s[1..s.len() - 1].to_string();
            continue;
        }

        if s == before {
            break;
        }
    }

    if let Some(caps) = malformed_token_regex().captures(&s) {
        let candidate = if let Some(m) = caps.get(1) {
            unescape_kv_string(m.as_str(), true)
        } else if let Some(m) = caps.get(2) {
            unescape_kv_string(m.as_str(), false)
        } else if let Some(m) = caps.get(3) {
            m.as_str().to_string()
        } else {
            String::new()
        };
        let trimmed_candidate = strip_bearer_prefix(&candidate).trim();
        if trimmed_candidate.is_empty()
            || trimmed_candidate.eq_ignore_ascii_case("null")
            || trimmed_candidate.eq_ignore_ascii_case("undefined")
        {
            return String::new();
        }
        if trimmed_candidate != s {
            return extract_clean_auth_token_depth(trimmed_candidate, depth - 1);
        }
        return trimmed_candidate.to_string();
    }
    if s.starts_with('{') {
        return String::new();
    }

    strip_bearer_prefix(&s).trim().to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Dark,
    Light,
    Ansi,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::Dark
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub attendance_target: f64,
    pub lazy_submit_enabled: bool,
    pub lazy_base_delay_sec: f64,
    pub lazy_max_jitter_sec: f64,
    pub theme: ThemeMode,
    pub parent_course_hash: Option<String>,
    pub default_language_id: Option<i64>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            attendance_target: generated_specs::DEFAULT_ATTENDANCE_TARGET,
            lazy_submit_enabled: false,
            lazy_base_delay_sec: generated_specs::DEFAULT_LAZY_BASE_DELAY_SEC,
            lazy_max_jitter_sec: generated_specs::DEFAULT_LAZY_MAX_JITTER_SEC,
            theme: ThemeMode::Dark,
            parent_course_hash: None,
            default_language_id: None,
        }
    }
}

impl AppSettings {
    pub fn load_from(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read settings from {}: {}", path.display(), e))?;
        if content.trim().is_empty() {
            return Ok(Self::default());
        }
        serde_json::from_str::<Self>(&content)
            .map_err(|e| format!("Failed to parse settings at {}: {}", path.display(), e))
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "Failed to create settings directory {}: {}",
                    parent.display(),
                    e
                )
            })?;
        }
        let pretty = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize settings: {}", e))?;
        fs::write(path, format!("{}\n", pretty))
            .map_err(|e| format!("Failed to write settings to {}: {}", path.display(), e))
    }

    pub fn load() -> Result<Self, String> {
        let path = Config::settings_path()?;
        Self::load_from(&path)
    }

    pub fn load_or_default() -> Self {
        Self::load().unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Config::settings_path()?;
        self.save_to(&path)
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub auth_token: String,
    pub parent_course_hash: Option<String>,
    pub typesafe_api_key: Option<String>,
    pub supabase_url: String,
    pub supabase_anon_key: String,
    pub supabase_edge_url: String,
    pub lms_base_url: String,
    pub mess_base_url: String,
    pub judge0_base_url: String,
    pub jev_base_url: String,
    pub github_releases_url: String,
    pub proxy_secret: Option<String>,
    pub user_agent: String,
    pub telemetry_enabled: Arc<AtomicBool>,
}

impl Config {
    pub fn is_isolated_config_dir() -> bool {
        env_non_empty("NEWTON_CONFIG_DIR").is_some()
    }

    pub fn config_dir() -> Result<PathBuf, String> {
        if let Some(dir) = env_non_empty("NEWTON_CONFIG_DIR") {
            return Ok(PathBuf::from(dir));
        }
        let home = env_non_empty("HOME")
            .or_else(|| env_non_empty("USERPROFILE"))
            .ok_or_else(|| {
                "Could not determine user home directory (set NEWTON_CONFIG_DIR or HOME)."
                    .to_string()
            })?;
        Ok(PathBuf::from(home).join(".config").join("newton"))
    }

    pub fn auth_key_path() -> Result<PathBuf, String> {
        Ok(Self::config_dir()?.join("auth.key"))
    }

    pub fn settings_path() -> Result<PathBuf, String> {
        Ok(Self::config_dir()?.join("settings.json"))
    }

    pub fn cache_dir() -> Result<PathBuf, String> {
        Ok(Self::config_dir()?.join("cache"))
    }

    pub fn cache_file(name: &str) -> Result<PathBuf, String> {
        Ok(Self::cache_dir()?.join(name))
    }

    pub fn load() -> Result<Self, String> {
        let auth_token = Self::resolve_auth_token()?;
        Self::load_with_token(auth_token)
    }

    pub fn load_optional_auth(token_override: Option<String>) -> Result<Self, String> {
        let token = match token_override {
            Some(raw) => {
                let clean = extract_clean_auth_token(&raw);
                if clean.is_empty() {
                    return Err("Provided --token is empty or invalid.".to_string());
                }
                clean
            }
            None => Self::resolve_auth_token().unwrap_or_default(),
        };
        Self::load_with_token(token)
    }

    pub fn load_with_token(auth_token: String) -> Result<Self, String> {
        let clean_token = extract_clean_auth_token(&auth_token);

        let parent_course_hash = env_non_empty("NEWTON_PARENT_COURSE_HASH").or_else(|| {
            AppSettings::load_or_default()
                .parent_course_hash
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
        let typesafe_api_key = env_non_empty("TYPESAFE_API_KEY");

        let supabase_url = env_non_empty("NEWTON_SUPABASE_URL")
            .or_else(|| env_non_empty("SUPABASE_URL"))
            .unwrap_or_else(|| generated_specs::SUPABASE_URL.to_string())
            .trim_end_matches('/')
            .to_string();

        let supabase_anon_key = env_non_empty("NEWTON_SUPABASE_ANON_KEY")
            .or_else(|| env_non_empty("SUPABASE_ANON_KEY"))
            .unwrap_or_else(|| generated_specs::SUPABASE_ANON_KEY.to_string());

        let supabase_edge_url = env_non_empty("NEWTON_SUPABASE_EDGE_URL")
            .unwrap_or_else(|| generated_specs::SUPABASE_EDGE_FUNCTION_URL.to_string())
            .trim_end_matches('/')
            .to_string();

        let lms_base_url = env_non_empty("NEWTON_LMS_URL")
            .unwrap_or_else(|| generated_specs::PORTAL_ORIGIN.to_string())
            .trim_end_matches('/')
            .to_string();

        let mess_base_url = env_non_empty("NEWTON_MESS_URL")
            .unwrap_or_else(|| generated_specs::MENU_REMOTE_URL.to_string())
            .trim_end_matches('/')
            .to_string();

        let judge0_base_url = env_non_empty("NEWTON_JUDGE0_URL")
            .unwrap_or_else(|| DEFAULT_JUDGE0_URL.to_string())
            .trim_end_matches('/')
            .to_string();

        let jev_base_url = env_non_empty("NEWTON_JEV_URL")
            .or_else(|| env_non_empty("TYPESAFE_JEV_URL"))
            .unwrap_or_else(|| DEFAULT_JEV_URL.to_string())
            .trim_end_matches('/')
            .to_string();

        let github_releases_url = env_non_empty("NEWTON_GITHUB_RELEASES_URL")
            .unwrap_or_else(|| DEFAULT_GITHUB_RELEASES_URL.to_string());

        let proxy_secret = env_non_empty("NEWTON_PROXY_SECRET");
        let user_agent =
            env_non_empty("NEWTON_USER_AGENT").unwrap_or_else(|| DEFAULT_USER_AGENT.to_string());

        Ok(Self {
            auth_token: clean_token,
            parent_course_hash,
            typesafe_api_key,
            supabase_url,
            supabase_anon_key,
            supabase_edge_url,
            lms_base_url,
            mess_base_url,
            judge0_base_url,
            jev_base_url,
            github_releases_url,
            proxy_secret,
            user_agent,
            telemetry_enabled: Arc::new(AtomicBool::new(true)),
        })
    }

    pub fn require_auth_token(&self) -> Result<&str, String> {
        if self.auth_token.trim().is_empty() {
            Err(
                "Newton Auth Token not found. Set NEWTON_AUTH_TOKEN or run 'newnewton setup <AUTH_TOKEN>'."
                    .to_string(),
            )
        } else {
            Ok(&self.auth_token)
        }
    }

    #[allow(dead_code)]
    pub fn from_env() -> Result<Self, String> {
        Self::load()
    }

    pub fn resolve_auth_token() -> Result<String, String> {
        if let Some(raw) = env_non_empty("NEWTON_AUTH_TOKEN") {
            let clean = extract_clean_auth_token(&raw);
            if !clean.is_empty() {
                return Ok(clean);
            }
        }

        // When NEWTON_CONFIG_DIR is set, stay strictly isolated from CWD / host $HOME credentials.
        if Self::is_isolated_config_dir() {
            let cfg_dir = Self::config_dir()?;
            for candidate in [cfg_dir.join("auth.key"), cfg_dir.join("auth-token")] {
                if candidate.exists() {
                    if let Ok(content) = fs::read_to_string(&candidate) {
                        let clean = extract_clean_auth_token(&content);
                        if !clean.is_empty() {
                            return Ok(clean);
                        }
                    }
                }
            }
            return Err("Newton Auth Token not found in isolated NEWTON_CONFIG_DIR. Set NEWTON_AUTH_TOKEN or run 'newnewton setup <AUTH_TOKEN>'".to_string());
        }

        // Check common locations relative to current working directory
        let mut candidate_paths = vec![
            PathBuf::from(".env/auth.key"),
            PathBuf::from("auth.key"),
            PathBuf::from("auth-token"),
            PathBuf::from(".auth.key"),
            PathBuf::from(".auth-token"),
            PathBuf::from("../.env/auth.key"),
            PathBuf::from("../../.env/auth.key"),
        ];

        // Check locations relative to executable's directory (portable across arbitrary working dirs)
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                candidate_paths.push(exe_dir.join(".env").join("auth.key"));
                candidate_paths.push(exe_dir.join("..").join(".env").join("auth.key"));
                candidate_paths.push(exe_dir.join("..").join("..").join(".env").join("auth.key"));
                candidate_paths.push(
                    exe_dir
                        .join("..")
                        .join("..")
                        .join("..")
                        .join(".env")
                        .join("auth.key"),
                );
            }
        }

        // Check user home directory configurations
        if let Some(home) = env_non_empty("HOME").or_else(|| env_non_empty("USERPROFILE")) {
            let home_path = PathBuf::from(home);
            candidate_paths.push(home_path.join(".config").join("newton").join("auth.key"));
            candidate_paths.push(home_path.join(".config").join("newton").join("auth-token"));
            candidate_paths.push(home_path.join(".newton").join("auth.key"));
            candidate_paths.push(home_path.join(".newton").join("auth-token"));
        }

        for path in &candidate_paths {
            if path.exists() {
                if let Ok(content) = fs::read_to_string(path) {
                    let clean = extract_clean_auth_token(&content);
                    if !clean.is_empty() {
                        return Ok(clean);
                    }
                }
            }
        }

        // Check MCP client configuration files for saved NEWTON_AUTH_TOKEN in environment block
        if let Some(home) = env_non_empty("HOME").or_else(|| env_non_empty("USERPROFILE")) {
            let home_path = PathBuf::from(home);
            let mcp_paths = vec![
                home_path.join(".cursor").join("mcp.json"),
                home_path.join("Library/Application Support/Claude/claude_desktop_config.json"),
                home_path.join(".config/Claude/claude_desktop_config.json"),
                home_path.join(".claude.json"),
                home_path.join(".codeium/windsurf/mcp_config.json"),
            ];

            for mcp_path in mcp_paths {
                if let Some(token) = Self::extract_token_from_mcp_config(&mcp_path) {
                    return Ok(token);
                }
            }
        }

        Err("Newton Auth Token not found. Set NEWTON_AUTH_TOKEN environment variable or run 'newnewton setup <AUTH_TOKEN>'".to_string())
    }

    pub fn extract_token_from_mcp_config(mcp_path: &Path) -> Option<String> {
        if !mcp_path.exists() {
            return None;
        }
        let content = fs::read_to_string(mcp_path).ok()?;
        let val = serde_json::from_str::<Value>(&content).ok()?;
        val.get("mcpServers")
            .and_then(|s| s.get("newnewton").or_else(|| s.get("newton-lms")))
            .and_then(|srv| srv.get("env"))
            .and_then(|env| env.get("NEWTON_AUTH_TOKEN"))
            .and_then(|t| t.as_str())
            .map(extract_clean_auth_token)
            .filter(|t| !t.is_empty())
    }

    pub fn is_telemetry_enabled(&self) -> bool {
        self.telemetry_enabled.load(Ordering::Relaxed)
    }

    pub fn set_telemetry_enabled(&self, enabled: bool) {
        self.telemetry_enabled.store(enabled, Ordering::Relaxed);
    }
}
