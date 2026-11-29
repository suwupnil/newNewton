use anyhow::Result;
use clap::Args;
use comfy_table::{Cell, Color, Table};

use super::CliContext;
use crate::api::mess::fetch_weekly_menu;
use crate::domain::mess::{resolve_day_menu, today_day_name, DAYS_OF_WEEK};

#[derive(Args, Debug, Clone, Default)]
pub struct MessArgs {
    /// Day of week (e.g. monday, today, tomorrow)
    #[arg(long)]
    pub day: Option<String>,

    /// Meal window (breakfast, lunch, snacks, dinner)
    #[arg(long)]
    pub meal: Option<String>,

    /// Force refresh from remote mess menu source
    #[arg(long)]
    pub refresh: bool,
}

fn resolve_day_alias(day: Option<&str>) -> Option<String> {
    let raw = day?.trim().to_lowercase();
    if raw == "today" {
        return Some(today_day_name().to_string());
    }
    if raw == "tomorrow" {
        let today = today_day_name();
        let idx = DAYS_OF_WEEK.iter().position(|&d| d == today).unwrap_or(0);
        let next = DAYS_OF_WEEK[(idx + 1) % DAYS_OF_WEEK.len()];
        return Some(next.to_string());
    }
    Some(raw)
}

pub async fn execute(args: MessArgs, ctx: CliContext) -> Result<()> {
    let weekly = fetch_weekly_menu(None).await?;
    let day_opt = resolve_day_alias(args.day.as_deref());
    let mut view = resolve_day_menu(&weekly, day_opt.as_deref());

    if let Some(meal_filter) = args.meal.as_deref() {
        let mf = meal_filter.trim().to_lowercase();
        view.meals
            .retain(|m| m.key == mf || m.label.to_lowercase() == mf);
    }

    if ctx.json {
        println!("{}", serde_json::to_string_pretty(&view)?);
        return Ok(());
    }

    println!("Campus Mess Menu — {}", view.day.to_uppercase());
    let mut table = Table::new();
    table.set_header(vec!["Meal", "Window", "Main Dishes", "Sides / Staples"]);

    for meal in &view.meals {
        let label = if meal.is_live {
            format!("● {} (LIVE)", meal.label)
        } else {
            meal.label.clone()
        };
        let label_cell = if meal.is_live {
            Cell::new(label).fg(Color::Green)
        } else {
            Cell::new(label)
        };
        let main_str = if meal.main_dishes.is_empty() {
            "—".to_string()
        } else {
            meal.main_dishes.join(", ")
        };
        let side_str = if meal.side_dishes.is_empty() {
            "—".to_string()
        } else {
            meal.side_dishes.join(", ")
        };
        table.add_row(vec![
            label_cell,
            Cell::new(&meal.time_range),
            Cell::new(main_str),
            Cell::new(side_str),
        ]);
    }

    println!("{table}");
    Ok(())
}
