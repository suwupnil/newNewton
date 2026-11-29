use anyhow::{Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;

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

const BUNDLED_MENU_JSON: &str = include_str!("../../../menu.json");

pub async fn fetch_weekly_menu(remote_url: Option<&str>) -> Result<WeeklyMenu> {
    let raw_url = remote_url.unwrap_or(MENU_REMOTE_URL).trim_end_matches('/');
    let url = if raw_url.ends_with(".json") {
        raw_url.to_string()
    } else {
        format!("{}/menu.json", raw_url)
    };

    if let Ok(client) = Client::builder().timeout(Duration::from_secs(8)).build() {
        if let Ok(resp) = client.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(menu) = resp.json::<WeeklyMenu>().await {
                    return Ok(menu);
                }
            }
        }
    }

    let menu: WeeklyMenu = serde_json::from_str(BUNDLED_MENU_JSON)
        .context("Failed to parse bundled fallback mess menu JSON")?;
    Ok(menu)
}
