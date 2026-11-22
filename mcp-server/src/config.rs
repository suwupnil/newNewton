use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Config {
    pub auth_token: String,
    pub parent_course_hash: Option<String>,
    pub typesafe_api_key: Option<String>,
    pub supabase_url: String,
    pub supabase_anon_key: String,
    pub lms_base_url: String,
    pub judge0_base_url: String,
    pub jev_base_url: String,
    pub proxy_secret: Option<String>,
    pub user_agent: String,
    pub telemetry_enabled: Arc<AtomicBool>,
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let auth_token = Self::resolve_auth_token()?;
        Self::load_with_token(auth_token)
    }

    pub fn load_with_token(auth_token: String) -> Result<Self, String> {
        let parent_course_hash = std::env::var("NEWTON_PARENT_COURSE_HASH")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let typesafe_api_key = std::env::var("TYPESAFE_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());

        let supabase_url = std::env::var("SUPABASE_URL")
            .unwrap_or_else(|_| "https://wwxqskccvcpimcgctskm.supabase.co".to_string());
        let supabase_anon_key = std::env::var("SUPABASE_ANON_KEY").unwrap_or_else(|_| {
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6Ind3eHFza2NjdmNwaW1jZ2N0c2ttIiwicm9sZSI6ImFub24iLCJpYXQiOjE3OTE3MjM2MjgsImV4cCI6MjEwNzI5OTYyOH0.uEXGkzcIXbqyU5lRnFVyAF0c04YI0SoED6p98EYrbcc".to_string()
        });

        let lms_base_url = std::env::var("NEWTON_LMS_URL")
            .unwrap_or_else(|_| "https://my.newtonschool.co".to_string());
        let judge0_base_url = std::env::var("NEWTON_JUDGE0_URL")
            .unwrap_or_else(|_| "https://judge0-public.newtonschool.co".to_string());
        let jev_base_url = std::env::var("TYPESAFE_JEV_URL")
            .unwrap_or_else(|_| "https://api.typesafe.ai/v1/systemone".to_string());

        let proxy_secret = std::env::var("NEWTON_PROXY_SECRET")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let user_agent = std::env::var("NEWTON_USER_AGENT").unwrap_or_else(|_| {
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".to_string()
        });

        Ok(Self {
            auth_token,
            parent_course_hash,
            typesafe_api_key,
            supabase_url,
            supabase_anon_key,
            lms_base_url,
            judge0_base_url,
            jev_base_url,
            proxy_secret,
            user_agent,
            telemetry_enabled: Arc::new(AtomicBool::new(true)),
        })
    }

    #[allow(dead_code)]
    pub fn from_env() -> Result<Self, String> {
        Self::load()
    }

    pub fn resolve_auth_token() -> Result<String, String> {
        if let Ok(token) = std::env::var("NEWTON_AUTH_TOKEN") {
            let trimmed = token.trim().to_string();
            if !trimmed.is_empty() {
                return Ok(trimmed);
            }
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
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            let home_path = PathBuf::from(home);
            candidate_paths.push(home_path.join(".config").join("newton").join("auth.key"));
            candidate_paths.push(home_path.join(".config").join("newton").join("auth-token"));
            candidate_paths.push(home_path.join(".newton").join("auth.key"));
            candidate_paths.push(home_path.join(".newton").join("auth-token"));
        }

        for path in &candidate_paths {
            if path.exists() {
                if let Ok(content) = fs::read_to_string(path) {
                    let trimmed = content.trim().to_string();
                    if !trimmed.is_empty() {
                        return Ok(trimmed);
                    }
                }
            }
        }

        // Check MCP client configuration files for saved NEWTON_AUTH_TOKEN in environment block
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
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

    pub fn extract_token_from_mcp_config(mcp_path: &std::path::Path) -> Option<String> {
        if !mcp_path.exists() {
            return None;
        }
        let content = fs::read_to_string(mcp_path).ok()?;
        let val = serde_json::from_str::<serde_json::Value>(&content).ok()?;
        val.get("mcpServers")
            .and_then(|s| s.get("newnewton").or_else(|| s.get("newton-lms")))
            .and_then(|srv| srv.get("env"))
            .and_then(|env| env.get("NEWTON_AUTH_TOKEN"))
            .and_then(|t| t.as_str())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
    }

    pub fn is_telemetry_enabled(&self) -> bool {
        self.telemetry_enabled.load(Ordering::Relaxed)
    }

    pub fn set_telemetry_enabled(&self, enabled: bool) {
        self.telemetry_enabled.store(enabled, Ordering::Relaxed);
    }
}
