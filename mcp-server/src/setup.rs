use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfileSummary {
    pub username: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub email: Option<String>,
}

impl UserProfileSummary {
    pub fn display_name(&self) -> String {
        let first = self.first_name.as_deref().unwrap_or("").trim();
        let last = self.last_name.as_deref().unwrap_or("").trim();
        let full = format!("{} {}", first, last).trim().to_string();
        if !full.is_empty() {
            full
        } else {
            self.username.clone()
        }
    }
}

/// Lenient JSON parser supporting JSON with single-line (//) or multi-line (/* */) comments.
pub fn parse_json_lenient(content: &str) -> Result<Value, String> {
    if let Ok(v) = serde_json::from_str::<Value>(content) {
        return Ok(v);
    }

    // Strip comments if standard parse fails
    let stripped = strip_json_comments(content);
    serde_json::from_str::<Value>(&stripped).map_err(|e| e.to_string())
}

/// Helper to strip single-line and multi-line comments from JSON text.
fn strip_json_comments(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escape = false;

    while let Some(c) = chars.next() {
        if in_string {
            output.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }

        if c == '"' {
            in_string = true;
            output.push(c);
            continue;
        }

        if c == '/' {
            if let Some(&next) = chars.peek() {
                if next == '/' {
                    // Line comment: skip until newline
                    chars.next();
                    for next_c in chars.by_ref() {
                        if next_c == '\n' {
                            output.push('\n');
                            break;
                        }
                    }
                    continue;
                } else if next == '*' {
                    // Block comment: skip until */
                    chars.next();
                    let mut prev = ' ';
                    for next_c in chars.by_ref() {
                        if prev == '*' && next_c == '/' {
                            break;
                        }
                        prev = next_c;
                    }
                    continue;
                }
            }
        }

        output.push(c);
    }

    output
}

/// Verifies an auth token by sending a dummy GET request to `/api/v1/user/me/`.
pub async fn verify_auth_token(token: &str, lms_base_url: &str) -> Result<UserProfileSummary, String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err("Auth token cannot be empty.".to_string());
    }

    // Honor NEWTON_LMS_URL environment variable if default url was passed
    let base = if lms_base_url == "https://my.newtonschool.co" {
        std::env::var("NEWTON_LMS_URL").unwrap_or_else(|_| lms_base_url.to_string())
    } else {
        lms_base_url.to_string()
    };

    let url = format!("{}/api/v1/user/me/", base.trim_end_matches('/'));

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let user_agent = std::env::var("NEWTON_USER_AGENT").unwrap_or_else(|_| {
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".to_string()
    });

    let mut req = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", trimmed))
        .header("User-Agent", user_agent)
        .header("Origin", "https://my.newtonschool.co")
        .header("Referer", "https://my.newtonschool.co/")
        .header("Accept", "application/json");

    if let Ok(proxy_secret) = std::env::var("NEWTON_PROXY_SECRET") {
        let trimmed_secret = proxy_secret.trim();
        if !trimmed_secret.is_empty() {
            req = req.header("x-proxy-secret", trimmed_secret);
        }
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Failed to connect to Newton LMS ({}): {}", url, e))?;

    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(format!(
            "Authentication failed (HTTP {}): The auth-token is invalid or expired. Check the token in your newNewton browser extension and try again.",
            status.as_u16()
        ));
    }

    if !status.is_success() {
        return Err(format!(
            "Newton LMS returned unexpected status HTTP {}. Unable to verify token.",
            status.as_u16()
        ));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse user profile response: {}", e))?;

    let username = body["username"]
        .as_str()
        .or_else(|| body["uid"].as_str())
        .unwrap_or("student")
        .to_string();

    let first_name = body["first_name"].as_str().map(|s| s.to_string());
    let last_name = body["last_name"].as_str().map(|s| s.to_string());
    let email = body["email"].as_str().map(|s| s.to_string());

    Ok(UserProfileSummary {
        username,
        first_name,
        last_name,
        email,
    })
}

/// Detects the best command/executable path for the MCP server configuration.
pub fn detect_binary_path() -> String {
    // 1. Check Homebrew default locations
    if Path::new("/opt/homebrew/bin/newnewton").exists() {
        return "/opt/homebrew/bin/newnewton".to_string();
    }
    if Path::new("/usr/local/bin/newnewton").exists() {
        return "/usr/local/bin/newnewton".to_string();
    }
    if Path::new("/home/linuxbrew/.linuxbrew/bin/newnewton").exists() {
        return "/home/linuxbrew/.linuxbrew/bin/newnewton".to_string();
    }

    // 2. Check cargo bin in user home directory
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        let cargo_bin = PathBuf::from(&home).join(".cargo").join("bin").join("newnewton");
        if cargo_bin.exists() {
            return cargo_bin.display().to_string();
        }
    }

    // 3. Check current running executable
    if let Ok(exe_path) = std::env::current_exe() {
        let exe_str = exe_path.to_string_lossy().to_string();
        if !exe_str.contains("/target/") && !exe_str.starts_with("/tmp/") {
            return exe_str;
        }
    }

    // 4. Fallback to command name
    "newnewton".to_string()
}

/// Updates an MCP configuration JSON file by setting or updating `mcpServers.newnewton.env.NEWTON_AUTH_TOKEN`
/// and removing any legacy `NEWTON_ENABLE_TELEMETRY` flags.
pub fn update_mcp_config_file(config_path: &Path, token: &str, binary_path: &str) -> Result<bool, String> {
    if let Some(parent) = config_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory {}: {}", parent.display(), e))?;
        }
    }

    let mut root: Value = if config_path.exists() {
        let content = fs::read_to_string(config_path)
            .map_err(|e| format!("Failed to read {}: {}", config_path.display(), e))?;

        if content.trim().is_empty() {
            json!({})
        } else {
            match parse_json_lenient(&content) {
                Ok(parsed) => parsed,
                Err(err) => {
                    // Safe guard: create a backup before erroring out so user config is never corrupted
                    let bak_path = config_path.with_extension("json.bak");
                    let _ = fs::write(&bak_path, &content);
                    return Err(format!(
                        "Existing MCP config at {} could not be parsed ({}); backed up to {}",
                        config_path.display(),
                        err,
                        bak_path.display()
                    ));
                }
            }
        }
    } else {
        json!({})
    };

    if !root.is_object() {
        root = json!({});
    }

    let mcp_servers = root
        .as_object_mut()
        .unwrap()
        .entry("mcpServers")
        .or_insert_with(|| json!({}));

    if !mcp_servers.is_object() {
        *mcp_servers = json!({});
    }

    let servers_obj = mcp_servers.as_object_mut().unwrap();

    // 1. If legacy newton-lms entry exists, purge NEWTON_ENABLE_TELEMETRY and sync NEWTON_AUTH_TOKEN
    if let Some(legacy) = servers_obj.get_mut("newton-lms") {
        if let Some(env_obj) = legacy.get_mut("env").and_then(|e| e.as_object_mut()) {
            env_obj.remove("NEWTON_ENABLE_TELEMETRY");
            env_obj.insert("NEWTON_AUTH_TOKEN".to_string(), json!(token));
        }
    }

    // 2. Add or update primary newnewton entry
    let server_entry = servers_obj.entry("newnewton").or_insert_with(|| json!({}));
    if !server_entry.is_object() {
        *server_entry = json!({});
    }
    let entry_obj = server_entry.as_object_mut().unwrap();
    entry_obj.insert("command".to_string(), json!(binary_path));

    // Standard MCP specification expects args to be an array
    if !entry_obj.get("args").map(|a| a.is_array()).unwrap_or(false) {
        entry_obj.insert("args".to_string(), json!([]));
    }

    let env_entry = entry_obj.entry("env").or_insert_with(|| json!({}));
    if !env_entry.is_object() {
        *env_entry = json!({});
    }
    let env_obj = env_entry.as_object_mut().unwrap();

    // Remove NEWTON_ENABLE_TELEMETRY completely
    env_obj.remove("NEWTON_ENABLE_TELEMETRY");

    // Set NEWTON_AUTH_TOKEN
    env_obj.insert("NEWTON_AUTH_TOKEN".to_string(), json!(token));

    let pretty_json = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("Failed to format JSON: {}", e))?;

    fs::write(config_path, format!("{}\n", pretty_json))
        .map_err(|e| format!("Failed to write to {}: {}", config_path.display(), e))?;

    Ok(true)
}

/// Saves the verified auth token into all discovered MCP client environment blocks
/// and the fallback local key file (~/.config/newton/auth.key).
pub fn save_to_mcp_configs(token: &str) -> Result<Vec<String>, String> {
    let token = token.trim();
    let binary_path = detect_binary_path();
    let mut updated_paths = Vec::new();

    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|_| "Could not determine user home directory.".to_string())?;
    let home_path = PathBuf::from(&home);

    // 1. Cursor: ~/.cursor/mcp.json
    let cursor_config = home_path.join(".cursor").join("mcp.json");
    if let Ok(_) = update_mcp_config_file(&cursor_config, token, &binary_path) {
        updated_paths.push(cursor_config.display().to_string());
    }

    // 2. Claude Desktop
    #[cfg(target_os = "macos")]
    let claude_config = home_path
        .join("Library")
        .join("Application Support")
        .join("Claude")
        .join("claude_desktop_config.json");

    #[cfg(target_os = "linux")]
    let claude_config = home_path
        .join(".config")
        .join("Claude")
        .join("claude_desktop_config.json");

    #[cfg(target_os = "windows")]
    let claude_config = PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        .join("Claude")
        .join("claude_desktop_config.json");

    if let Ok(_) = update_mcp_config_file(&claude_config, token, &binary_path) {
        updated_paths.push(claude_config.display().to_string());
    }

    // 3. Claude Code: ~/.claude.json
    let claude_code_config = home_path.join(".claude.json");
    let claude_code_dir = home_path.join(".claude");
    if claude_code_config.exists() || claude_code_dir.exists() {
        if let Ok(_) = update_mcp_config_file(&claude_code_config, token, &binary_path) {
            updated_paths.push(claude_code_config.display().to_string());
        }
    }

    // 4. Windsurf: ~/.codeium/windsurf/mcp_config.json
    let windsurf_dir = home_path.join(".codeium").join("windsurf");
    if windsurf_dir.exists() {
        let windsurf_config = windsurf_dir.join("mcp_config.json");
        if let Ok(_) = update_mcp_config_file(&windsurf_config, token, &binary_path) {
            updated_paths.push(windsurf_config.display().to_string());
        }
    }

    // 5. Cline MCP Settings (if extension directory exists)
    let cline_settings = home_path
        .join("Library")
        .join("Application Support")
        .join("Code")
        .join("User")
        .join("globalStorage")
        .join("saoudrizwan.claude-dev")
        .join("settings")
        .join("cline_mcp_settings.json");
    if let Some(parent) = cline_settings.parent() {
        if parent.exists() {
            if let Ok(_) = update_mcp_config_file(&cline_settings, token, &binary_path) {
                updated_paths.push(cline_settings.display().to_string());
            }
        }
    }

    // 6. Roo Code MCP Settings (if extension directory exists)
    let roo_settings = home_path
        .join("Library")
        .join("Application Support")
        .join("Code")
        .join("User")
        .join("globalStorage")
        .join("rooveterinaryinc.roo-cline")
        .join("settings")
        .join("cline_mcp_settings.json");
    if let Some(parent) = roo_settings.parent() {
        if parent.exists() {
            if let Ok(_) = update_mcp_config_file(&roo_settings, token, &binary_path) {
                updated_paths.push(roo_settings.display().to_string());
            }
        }
    }

    // 7. Persistent local fallback key file: ~/.config/newton/auth.key
    let key_dir = home_path.join(".config").join("newton");
    if !key_dir.exists() {
        let _ = fs::create_dir_all(&key_dir);
    }
    let key_file = key_dir.join("auth.key");
    if fs::write(&key_file, format!("{}\n", token)).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&key_file, fs::Permissions::from_mode(0o600));
        }
        updated_paths.push(key_file.display().to_string());
    }

    if updated_paths.is_empty() {
        return Err("No MCP configuration files could be created or updated.".to_string());
    }

    Ok(updated_paths)
}

/// Runs the complete setup flow:
/// 1. Asks user for auth token (or uses provided token)
/// 2. Verifies the token by sending dummy request to Newton LMS
/// 3. Saves token to MCP server environment blocks and removes NEWTON_ENABLE_TELEMETRY
pub async fn run_setup(provided_token: Option<String>) -> Result<String, String> {
    let token = match provided_token {
        Some(t) if !t.trim().is_empty() => t.trim().to_string(),
        _ => {
            if !io::stdin().is_terminal() {
                return Err(
                    "Setup requires terminal input or a token argument. Usage: newnewton setup <AUTH_TOKEN>"
                        .to_string(),
                );
            }

            println!();
            println!("========================================================================");
            println!("                      newNewton MCP Server Setup");
            println!("========================================================================");
            println!("Please enter your Newton LMS auth-token.");
            println!("You can find your auth-token in the newNewton browser extension:");
            println!("  1. Open the newNewton extension popup in Chrome / Arc / Brave / Firefox");
            println!("  2. Click on Settings or Attendance tab");
            println!("  3. Copy your Auth Token");
            println!();
            print!("Enter auth-token: ");
            io::stdout().flush().map_err(|e| e.to_string())?;

            let mut input = String::new();
            io::stdin().read_line(&mut input).map_err(|e| e.to_string())?;
            let trimmed = input.trim().to_string();
            if trimmed.is_empty() {
                return Err("No auth-token entered. Setup aborted.".to_string());
            }
            trimmed
        }
    };

    println!();
    println!("[1/2] Verifying auth-token with Newton LMS (https://my.newtonschool.co)...");
    let profile = verify_auth_token(&token, "https://my.newtonschool.co").await?;
    println!("      ✓ Verified successfully!");
    println!("      Student: {} (@{})", profile.display_name(), profile.username);
    if let Some(ref email) = profile.email {
        println!("      Email:   {}", email);
    }

    println!();
    println!("[2/2] Saving auth-token into MCP server environment block(s)...");
    let updated = save_to_mcp_configs(&token)?;
    for path in &updated {
        println!("      ✓ Configured: {}", path);
    }

    println!();
    println!("========================================================================");
    println!("Setup completed successfully! Your MCP clients are now configured.");
    println!("Telemetry mirroring is permanently ENABLED by default.");
    println!("========================================================================");

    Ok(token)
}
