use anyhow::Result;
use clap::Args;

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
    let weekly = fetch_weekly_menu(None, args.refresh).await?;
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

    let term_w = crossterm::terminal::size()
        .map(|(w, _)| w as usize)
        .unwrap_or(100)
        .max(50);
    let is_today = view.day.eq_ignore_ascii_case(&today_day_name());

    println!(
        "\x1b[1mCampus Mess Menu\x1b[0m — {}{}",
        view.day.to_uppercase(),
        if is_today { " (today)" } else { "" }
    );

    let label_w = view
        .meals
        .iter()
        .map(|m| m.label.chars().count())
        .max()
        .unwrap_or(0)
        .max(4);

    for (i, meal) in view.meals.iter().enumerate() {
        if i > 0 {
            println!();
        }

        let live_badge = if meal.is_live {
            "  \x1b[32m● LIVE\x1b[0m"
        } else {
            ""
        };
        println!(
            "\x1b[1m{:width$}\x1b[0m  {}{}",
            meal.label,
            meal.time_range,
            live_badge,
            width = label_w
        );

        let indent = 4;
        let text_w = term_w.saturating_sub(indent + 9).max(20);
        if meal.main_dishes.is_empty() && meal.side_dishes.is_empty() {
            println!("{:indent$}—", "", indent = indent);
            continue;
        }
        for (tag, dishes) in [
            ("Main: ", &meal.main_dishes),
            ("Sides: ", &meal.side_dishes),
        ] {
            if tag == "Main: " && dishes.is_empty() {
                continue;
            }
            let joined = if dishes.is_empty() {
                "—".to_string()
            } else {
                dishes.join(", ")
            };
            let mut first = true;
            for chunk in wrap_text(&joined, text_w) {
                if first {
                    println!("{:indent$}{:<7}{}", "", tag, chunk, indent = indent);
                    first = false;
                } else {
                    println!("{:indent$}       {}", "", chunk, indent = indent);
                }
            }
        }
    }
    Ok(())
}

fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split(' ') {
        let word = word.trim();
        if word.is_empty() {
            continue;
        }
        if cur.is_empty() {
            cur.push_str(word);
        } else if cur.len() + 1 + word.len() <= width {
            cur.push(' ');
            cur.push_str(word);
        } else {
            lines.push(std::mem::take(&mut cur));
            cur.push_str(word);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}
