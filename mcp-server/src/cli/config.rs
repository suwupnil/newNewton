use anyhow::{anyhow, bail, Result};
use clap::Args;
use comfy_table::{Cell, Color, Table};
use serde_json::json;
use std::fs;
use std::time::SystemTime;

use super::CliContext;
use crate::api::NewtonClient;
use crate::config::{extract_clean_auth_token, AppSettings, Config, ThemeMode};
use crate::setup;

#[derive(Args, Debug, Clone, Default)]
pub struct SetupArgs {
    /// Newton LMS auth token (prompts interactively if omitted)
    #[arg(id = "setup_token", value_name = "AUTH_TOKEN")]
    pub token: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct ConfigArgs {
    /// Show current configuration and settings
    #[arg(long)]
    pub show: bool,

    /// Set a setting value (repeatable). Keys: attendance-target, lazy-submit,
    /// lazy-delay, lazy-jitter, theme, parent-course-hash, default-language
    #[arg(long, value_name = "KEY=VALUE")]
    pub set: Vec<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct CacheArgs {
    /// Clear cached files
    #[arg(long)]
    pub clear: bool,
}

pub async fn execute_setup(args: SetupArgs, ctx: CliContext) -> Result<()> {
    let provided = args.token.or(ctx.token_override);

    if ctx.json {
        let raw = provided.ok_or_else(|| {
            anyhow!("--json setup requires an auth token argument or --token <AUTH_TOKEN>.")
        })?;
        let token = extract_clean_auth_token(&raw);
        if token.is_empty() {
            bail!("Provided auth token is empty or malformed.");
        }
        let profile = setup::verify_auth_token(&token, &ctx.config.lms_base_url)
            .await
            .map_err(|e| anyhow!(e))?;
        let configured_paths = setup::save_to_mcp_configs(&token).map_err(|e| anyhow!(e))?;
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "verified": true,
                "username": profile.username,
                "display_name": profile.display_name(),
                "email": profile.email,
                "configured_paths": configured_paths,
            }))?
        );
        return Ok(());
    }

    setup::run_setup(provided).await.map_err(|e| anyhow!(e))?;
    Ok(())
}

pub async fn execute_whoami(ctx: CliContext) -> Result<()> {
    ctx.require_auth_token().map_err(|e| anyhow!(e))?;
    let client = NewtonClient::new(ctx.config.clone()).map_err(|e| anyhow!(e))?;
    let profile = client
        .get_user_profile()
        .await
        .map_err(|e| anyhow!("Failed to fetch user profile: {}", e))?;

    if ctx.json {
        println!("{}", serde_json::to_string_pretty(&profile)?);
        return Ok(());
    }

    let first = profile.first_name.as_deref().unwrap_or("").trim();
    let last = profile.last_name.as_deref().unwrap_or("").trim();
    let full_name = match (first.is_empty(), last.is_empty()) {
        (true, true) => profile.username.clone(),
        (false, true) => first.to_string(),
        (true, false) => last.to_string(),
        (false, false) => format!("{} {}", first, last),
    };

    let mut table = Table::new();
    table.set_header(vec![Cell::new("Field").fg(Color::Cyan), Cell::new("Value")]);
    let mut row = |key: &str, value: Option<&str>| {
        table.add_row(vec![
            Cell::new(key).fg(Color::DarkGrey),
            Cell::new(value.filter(|v| !v.trim().is_empty()).unwrap_or("—")),
        ]);
    };
    row("Name", Some(&full_name));
    row("Username", Some(&profile.username));
    row("UID", profile.uid.as_deref());
    row("Email", profile.email.as_deref());
    row("Phone", profile.phone.as_deref());
    row("Batch", profile.batch.as_deref());
    row("Role", profile.role.as_deref());

    println!("{table}");
    Ok(())
}

fn settings_rows(settings: &AppSettings) -> Vec<(&'static str, String)> {
    vec![
        (
            "attendance_target",
            format!("{:.0}%", settings.attendance_target * 100.0),
        ),
        (
            "lazy_submit_enabled",
            settings.lazy_submit_enabled.to_string(),
        ),
        (
            "lazy_base_delay_sec",
            format!("{}s", settings.lazy_base_delay_sec),
        ),
        (
            "lazy_max_jitter_sec",
            format!("{}s", settings.lazy_max_jitter_sec),
        ),
        ("theme", format!("{:?}", settings.theme).to_lowercase()),
        (
            "parent_course_hash",
            settings
                .parent_course_hash
                .clone()
                .unwrap_or_else(|| "—".to_string()),
        ),
        (
            "default_language_id",
            settings
                .default_language_id
                .map(|v| v.to_string())
                .unwrap_or_else(|| "—".to_string()),
        ),
    ]
}

fn apply_setting(settings: &mut AppSettings, key: &str, value: &str) -> Result<()> {
    let key = key.trim().to_lowercase().replace('_', "-");
    match key.as_str() {
        "attendance-target" | "attendance_target" | "target" => {
            let v: f64 = value.trim().parse().map_err(|_| anyhow!("Invalid number: {}", value))?;
            settings.attendance_target = if v > 1.0 { v / 100.0 } else { v };
        }
        "lazy-submit" | "lazy_submit" | "lazy-submit-enabled" => {
            settings.lazy_submit_enabled = matches!(
                value.trim().to_lowercase().as_str(),
                "1" | "true" | "yes" | "on" | "enabled"
            );
        }
        "lazy-delay" | "lazy_base_delay" | "lazy-delay-sec" => {
            settings.lazy_base_delay_sec = value
                .trim()
                .parse()
                .map_err(|_| anyhow!("Invalid number: {}", value))?;
        }
        "lazy-jitter" | "lazy_max_jitter" | "lazy-jitter-sec" => {
            settings.lazy_max_jitter_sec = value
                .trim()
                .parse()
                .map_err(|_| anyhow!("Invalid number: {}", value))?;
        }
        "theme" => {
            settings.theme = match value.trim().to_lowercase().as_str() {
                "light" => ThemeMode::Light,
                "ansi" => ThemeMode::Ansi,
                _ => ThemeMode::Dark,
            };
        }
        "parent-course-hash" | "parent_course_hash" | "course-hash" => {
            let v = value.trim();
            settings.parent_course_hash = if v.is_empty() || v == "-" {
                None
            } else {
                Some(v.to_string())
            };
        }
        "default-language" | "default_language" | "language" => {
            let v = value.trim();
            settings.default_language_id = if v.is_empty() || v == "-" {
                None
            } else {
                Some(v.parse().map_err(|_| anyhow!("Invalid language id: {}", value))?)
            };
        }
        other => bail!("Unknown setting key '{}'. Valid keys: attendance-target, lazy-submit, lazy-delay, lazy-jitter, theme, parent-course-hash, default-language", other),
    }
    Ok(())
}

pub async fn execute_config(args: ConfigArgs, ctx: CliContext) -> Result<()> {
    let mut settings = ctx.settings.clone();

    for pair in &args.set {
        let (key, value) = pair
            .split_once('=')
            .ok_or_else(|| anyhow!("--set expects KEY=VALUE, got '{}'", pair))?;
        apply_setting(&mut settings, key, value)?;
    }
    if !args.set.is_empty() {
        settings.save().map_err(|e| anyhow!(e))?;
    }

    if ctx.json {
        println!("{}", serde_json::to_string_pretty(&settings)?);
        return Ok(());
    }

    if !args.set.is_empty() {
        println!(
            "Settings saved to {}",
            Config::settings_path().map_err(|e| anyhow!(e))?.display()
        );
    }

    let mut table = Table::new();
    table.set_header(vec![
        Cell::new("Setting").fg(Color::Cyan),
        Cell::new("Value"),
    ]);
    for (k, v) in settings_rows(&settings) {
        table.add_row(vec![Cell::new(k).fg(Color::DarkGrey), Cell::new(v)]);
    }
    println!("{table}");
    Ok(())
}

pub async fn execute_cache(args: CacheArgs, ctx: CliContext) -> Result<()> {
    let cache_dir = Config::cache_dir().map_err(|e| anyhow!(e))?;

    if args.clear {
        let mut removed = 0usize;
        if cache_dir.exists() {
            for entry in fs::read_dir(&cache_dir).map_err(|e| anyhow!(e))? {
                let entry = entry.map_err(|e| anyhow!(e))?;
                let p = entry.path();
                if p.is_file() {
                    fs::remove_file(&p).map_err(|e| anyhow!(e))?;
                    removed += 1;
                }
            }
        }
        if ctx.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({ "cleared": removed }))?
            );
        } else {
            println!(
                "Cleared {} cached file(s) from {}",
                removed,
                cache_dir.display()
            );
        }
        return Ok(());
    }

    let mut files: Vec<(String, u64, Option<SystemTime>)> = Vec::new();
    if cache_dir.exists() {
        for entry in fs::read_dir(&cache_dir).map_err(|e| anyhow!(e))? {
            let entry = entry.map_err(|e| anyhow!(e))?;
            let p = entry.path();
            if p.is_file() {
                let meta = entry.metadata().ok();
                files.push((
                    entry.file_name().to_string_lossy().to_string(),
                    meta.as_ref().map(|m| m.len()).unwrap_or(0),
                    meta.and_then(|m| m.modified().ok()),
                ));
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    if ctx.json {
        let arr: Vec<_> = files
            .iter()
            .map(|(n, s, m)| {
                json!({
                    "name": n,
                    "size_bytes": s,
                    "modified": m.map(|t| format!("{:?}", t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default())),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "cache_dir": cache_dir, "files": arr }))?
        );
        return Ok(());
    }

    if files.is_empty() {
        println!("Cache is empty ({}).", cache_dir.display());
        return Ok(());
    }

    let mut table = Table::new();
    table.set_header(vec![
        Cell::new("File").fg(Color::Cyan),
        Cell::new("Size").fg(Color::Cyan),
        Cell::new("Modified").fg(Color::Cyan),
    ]);
    for (name, size, mtime) in &files {
        let mtime_str = mtime
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| {
                chrono::DateTime::from_timestamp(d.as_secs() as i64, 0)
                    .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_else(|| "—".to_string())
            })
            .unwrap_or_else(|| "—".to_string());
        table.add_row(vec![
            Cell::new(name),
            Cell::new(format!("{} B", size)),
            Cell::new(mtime_str),
        ]);
    }
    println!("{table}");
    println!("Cache dir: {}", cache_dir.display());
    Ok(())
}

async fn fetch_latest_tag(releases_url: &str) -> Option<String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .user_agent(crate::config::DEFAULT_USER_AGENT)
        .build()
        .ok()?;
    let resp = client.get(releases_url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: serde_json::Value = resp.json().await.ok()?;
    let arr = body.as_array()?;
    arr.first()?
        .get("tag_name")?
        .as_str()
        .map(|s| s.to_string())
}

fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.trim_start_matches('v')
            .split('.')
            .filter_map(|p| p.trim().parse::<u64>().ok())
            .collect()
    };
    parse(a).cmp(&parse(b))
}

pub async fn execute_status(ctx: CliContext) -> Result<()> {
    let settings_path = Config::settings_path().map_err(|e| anyhow!(e))?;
    let auth_key_path = Config::auth_key_path().map_err(|e| anyhow!(e))?;
    let cache_dir = Config::cache_dir().map_err(|e| anyhow!(e))?;
    let auth_configured = !ctx.config.auth_token.trim().is_empty();
    let current_version = env!("CARGO_PKG_VERSION").to_string();

    let latest_tag = fetch_latest_tag(&ctx.config.github_releases_url).await;
    let update_status = match &latest_tag {
        Some(tag) => match version_cmp(tag, &current_version) {
            std::cmp::Ordering::Greater => format!("update available ({})", tag),
            std::cmp::Ordering::Equal => "up to date".to_string(),
            std::cmp::Ordering::Less => {
                format!("{} (newer than latest release {})", current_version, tag)
            }
        },
        None => "unknown (release check failed)".to_string(),
    };

    if ctx.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "version": current_version,
                "auth_configured": auth_configured,
                "auth_key_path": auth_key_path,
                "config_dir": Config::config_dir().ok(),
                "settings_path": settings_path,
                "cache_dir": cache_dir,
                "lms_url": ctx.config.lms_base_url,
                "judge0_url": ctx.config.judge0_base_url,
                "jev_url": ctx.config.jev_base_url,
                "jev_enabled": ctx.config.typesafe_api_key.is_some(),
                "supabase_url": ctx.config.supabase_url,
                "mess_url": ctx.config.mess_base_url,
                "proxy_enabled": ctx.config.proxy_secret.is_some(),
                "telemetry": "always_on",
                "latest_release": latest_tag,
                "update_status": update_status,
            }))?
        );
        return Ok(());
    }

    let mut table = Table::new();
    table.set_header(vec![Cell::new("Item").fg(Color::Cyan), Cell::new("Value")]);
    let mut row = |k: &str, v: String| {
        table.add_row(vec![Cell::new(k).fg(Color::DarkGrey), Cell::new(v)]);
    };
    row("Version", current_version);
    row(
        "Auth token",
        if auth_configured {
            format!("configured ({})", auth_key_path.display())
        } else {
            "NOT configured — run `newnewton setup <AUTH_TOKEN>`".to_string()
        },
    );
    row("LMS", ctx.config.lms_base_url.clone());
    row("Judge0", ctx.config.judge0_base_url.clone());
    row(
        "TypeSafe Jev",
        if ctx.config.typesafe_api_key.is_some() {
            "enabled".into()
        } else {
            "disabled (TYPESAFE_API_KEY unset)".into()
        },
    );
    row("Supabase", ctx.config.supabase_url.clone());
    row("Mess menu", ctx.config.mess_base_url.clone());
    row(
        "Proxy",
        if ctx.config.proxy_secret.is_some() {
            "enabled (NEWTON_PROXY_SECRET)".into()
        } else {
            "disabled".into()
        },
    );
    row("Telemetry", "always on".to_string());
    row("Update", update_status);
    row("Settings", settings_path.display().to_string());
    row("Cache dir", cache_dir.display().to_string());

    println!("{table}");
    Ok(())
}
