use anyhow::{Context, Result};
use chrono::{Datelike, Local, TimeZone};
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

    let raw_url = remote_url.unwrap_or(MENU_REMOTE_URL).trim_end_matches('/');
    let url = if raw_url.ends_with(".json") {
        raw_url.to_string()
    } else {
        format!("{}/menu.json", raw_url)
    };

    let client = Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .context("Failed to build HTTP client for mess menu")?;

    let resp = client
        .get(&url)
        .send()
        .await
        .with_context(|| format!("Failed to fetch mess menu from {}", url))?;

    if !resp.status().is_success() {
        anyhow::bail!("Mess menu endpoint returned HTTP {}", resp.status());
    }

    let menu: WeeklyMenu = resp
        .json()
        .await
        .context("Failed to parse mess menu JSON")?;

    if let Ok(cache_path) = Config::cache_file("mess_menu.json") {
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
