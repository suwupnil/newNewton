use chrono::{Datelike, Local, Timelike};
use serde::{Deserialize, Serialize};

use crate::api::mess::{DayMenu, WeeklyMenu};
use crate::generated_specs::{
    MealWindowSpec, COMMON_ITEMS, COMMON_KEYWORDS, MAIN_DISH_KEYWORDS, MEAL_WINDOWS,
};

fn is_secondary_dish(dish: &str) -> bool {
    let lower = dish.trim().to_lowercase();
    if COMMON_ITEMS.iter().any(|&item| item == lower) {
        return true;
    }
    if MAIN_DISH_KEYWORDS.iter().any(|&kw| lower.contains(kw)) {
        return false;
    }
    COMMON_KEYWORDS.iter().any(|&kw| lower.contains(kw))
}

pub const DAYS_OF_WEEK: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassifiedMeal {
    pub key: String,
    pub label: String,
    pub time_range: String,
    pub is_live: bool,
    pub main_dishes: Vec<String>,
    pub side_dishes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DayMenuView {
    pub day: String,
    pub meals: Vec<ClassifiedMeal>,
}

pub fn today_day_name() -> &'static str {
    let idx = Local::now().weekday().num_days_from_monday() as usize;
    DAYS_OF_WEEK.get(idx).copied().unwrap_or("monday")
}

pub fn normalize_day_name(input: &str) -> Option<&'static str> {
    let lower = input.trim().to_lowercase();
    match lower.as_str() {
        "mon" | "monday" => Some("monday"),
        "tue" | "tues" | "tuesday" => Some("tuesday"),
        "wed" | "wednesday" => Some("wednesday"),
        "thu" | "thur" | "thurs" | "thursday" => Some("thursday"),
        "fri" | "friday" => Some("friday"),
        "sat" | "saturday" => Some("saturday"),
        "sun" | "sunday" => Some("sunday"),
        _ => None,
    }
}

pub fn current_minutes_of_day() -> u32 {
    let now = Local::now();
    now.hour() * 60 + now.minute()
}

pub fn is_meal_live(window: &MealWindowSpec, now_min: u32) -> bool {
    now_min >= window.start_min && now_min <= window.end_min
}

pub fn classify_day_menu(day: &str, menu: &DayMenu, is_today: bool) -> DayMenuView {
    let now_min = current_minutes_of_day();
    let meals = MEAL_WINDOWS
        .iter()
        .map(|w| {
            let items = menu.items_for_meal(w.key);
            let mut main_dishes = Vec::new();
            let mut side_dishes = Vec::new();
            for item in items {
                if is_secondary_dish(item) {
                    side_dishes.push(item.clone());
                } else {
                    main_dishes.push(item.clone());
                }
            }
            ClassifiedMeal {
                key: w.key.to_string(),
                label: w.label.to_string(),
                time_range: w.time_range.to_string(),
                is_live: is_today && is_meal_live(w, now_min),
                main_dishes,
                side_dishes,
            }
        })
        .collect();

    DayMenuView {
        day: day.to_string(),
        meals,
    }
}

pub fn resolve_day_menu(weekly: &WeeklyMenu, day_arg: Option<&str>) -> DayMenuView {
    let today = today_day_name();
    let target_day = day_arg.and_then(normalize_day_name).unwrap_or(today);
    let is_today = target_day == today;

    let day_menu = weekly
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(target_day))
        .map(|(_, v)| v.clone())
        .unwrap_or(DayMenu {
            breakfast: vec![],
            lunch: vec![],
            snacks: vec![],
            dinner: vec![],
        });

    classify_day_menu(target_day, &day_menu, is_today)
}
