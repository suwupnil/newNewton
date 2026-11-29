use anyhow::{Context, Result};
use chrono::{Datelike, Local, TimeZone};
use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::time::Duration;

use crate::config::Config;
use crate::generated_specs::MENU_REMOTE_URL;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DayMenu {
    #[serde(default)]
    pub breakfast: Vec<String>,
    #[serde(default)]
    pub lunch: Vec<String>,
    #[serde(default)]
    pub snacks: Vec<String>,
    #[serde(default)]
    pub dinner: Vec<String>,
}

impl DayMenu {
    pub fn items_for_meal(&self, meal_key: &str) -> &[String] {
        match meal_key {
            "breakfast" => &self.breakfast,
            "lunch" => &self.lunch,
            "snacks" => &self.snacks,
            "dinner" => &self.dinner,
            _ => &[],
        }
    }
}

pub type WeeklyMenu = HashMap<String, DayMenu>;

#[derive(Debug, Serialize, Deserialize)]
struct CachedWeeklyMenu {
    fetched_at_unix: i64,
    menu: WeeklyMenu,
}

fn current_week_start_unix() -> i64 {
    let now = Local::now();
    let days_since_monday = now.weekday().num_days_from_monday() as i64;
    let monday_date = now.date_naive() - chrono::Duration::days(days_since_monday);
    if let Some(midnight) = monday_date.and_hms_opt(0, 0, 0) {
        if let Some(local_dt) = Local.from_local_datetime(&midnight).single() {
            return local_dt.timestamp();
        }
    }
    0
}

pub async fn fetch_weekly_menu(remote_url: Option<&str>) -> Result<WeeklyMenu> {
    let week_start = current_week_start_unix();

    if let Ok(cache_path) = Config::cache_file("mess_menu.json") {
        if let Ok(raw) = fs::read_to_string(&cache_path) {
            if let Ok(cached) = serde_json::from_str::<CachedWeeklyMenu>(&raw) {
                if cached.fetched_at_unix >= week_start {
                    return Ok(cached.menu);
                }
            }
        }
    }

    let origin = remote_url.unwrap_or(MENU_REMOTE_URL).trim_end_matches('/');

    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .context("Failed to build HTTP client for mess menu")?;

    let menu = scrape_weekly_menu(&client, origin).await?;

    if let Ok(cache_path) = Config::cache_file("mess_menu.json") {
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let cached = CachedWeeklyMenu {
            fetched_at_unix: Local::now().timestamp(),
            menu: menu.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&cached) {
            let _ = fs::write(cache_path, json);
        }
    }

    Ok(menu)
}

async fn scrape_weekly_menu(client: &Client, origin: &str) -> Result<WeeklyMenu> {
    let html_resp = client
        .get(origin)
        .send()
        .await
        .with_context(|| format!("Failed to fetch mess menu page from {}", origin))?;
    if !html_resp.status().is_success() {
        anyhow::bail!("Mess menu page returned HTTP {}", html_resp.status());
    }
    let html = html_resp
        .text()
        .await
        .context("Failed to read mess menu HTML")?;

    let chunk_re = Regex::new(r"/static/chunks/app/page-[a-f0-9]+\.js").unwrap();
    let chunk_path = chunk_re
        .find(&html)
        .map(|m| m.as_str())
        .context("Could not find Next.js page chunk in mess menu HTML")?;

    let chunk_url = format!("{}/_next{}", origin, chunk_path);
    let js_resp = client
        .get(&chunk_url)
        .send()
        .await
        .with_context(|| format!("Failed to fetch Next.js chunk from {}", chunk_url))?;
    if !js_resp.status().is_success() {
        anyhow::bail!("Mess menu JS chunk returned HTTP {}", js_resp.status());
    }
    let js = js_resp
        .text()
        .await
        .context("Failed to read mess menu JS chunk")?;

    let sig_re = Regex::new(r"Monday\s*:\s*\{\s*breakfast\s*:\s*\[").unwrap();
    let sig_match = sig_re
        .find(&js)
        .context("Monday menu signature not found in JS chunk")?;

    let start_idx = js[..sig_match.start()]
        .rfind('{')
        .context("Could not find opening brace for weekly menu object")?;

    let bytes = js.as_bytes();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut quote_char = b'"';
    let mut escaped = false;
    let mut end_idx = None;

    for (offset, &b) in bytes[start_idx..].iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == quote_char {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' | b'\'' => {
                in_string = true;
                quote_char = b;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end_idx = Some(start_idx + offset + 1);
                    break;
                }
            }
            _ => {}
        }
    }

    let end_idx = end_idx.context("Could not balance braces in mess menu JS object")?;
    let raw_obj = &js[start_idx..end_idx];

    let key_re = Regex::new(r#"([{,])\s*([A-Za-z_][A-Za-z0-9_]*)\s*:"#).unwrap();
    let json_str = key_re.replace_all(raw_obj, r#"$1"$2":"#);

    let menu: WeeklyMenu =
        serde_json::from_str(&json_str).context("Failed to parse scraped mess menu JSON")?;
    Ok(menu)
}
