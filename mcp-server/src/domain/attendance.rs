use anyhow::Result;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::api::NewtonClient;
use crate::generated_specs::{
    COURSE_ALIASES, DEFAULT_ATTENDANCE_TARGET, PRACTICAL_MARKERS, SECTION_STRIP_REGEX,
};

pub(crate) fn shorten_course_name(raw: &str) -> String {
    let trimmed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    for (full, alias) in COURSE_ALIASES {
        if trimmed.eq_ignore_ascii_case(full) {
            return (*alias).to_string();
        }
    }
    let lower = trimmed.to_lowercase();
    for (full, alias) in COURSE_ALIASES {
        let full_lower = full.to_lowercase();
        if lower == full_lower || lower.starts_with(&full_lower) {
            return (*alias).to_string();
        }
    }
    trimmed
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentAttendance {
    pub label: String,
    pub attended: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseAttendanceSummary {
    pub course_name: String,
    pub alias: String,
    pub attended: u32,
    pub total: u32,
    pub percentage: f64,
    pub can_skip: u32,
    pub classes_needed: u32,
    pub meets_target: bool,
    #[serde(default)]
    pub components: Vec<ComponentAttendance>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceReport {
    pub target: f64,
    pub overall_attended: u32,
    pub overall_total: u32,
    pub overall_percentage: f64,
    pub overall_can_skip: u32,
    pub overall_classes_needed: u32,
    pub courses: Vec<CourseAttendanceSummary>,
}

pub fn normalize_target(raw: f64) -> f64 {
    if raw > 1.0 && raw <= 100.0 {
        (raw / 100.0).clamp(0.01, 0.99)
    } else if raw > 0.0 && raw < 1.0 {
        raw.clamp(0.01, 0.99)
    } else {
        DEFAULT_ATTENDANCE_TARGET
    }
}

pub fn compute_skips_and_needed(attended: u32, total: u32, target: f64) -> (u32, u32) {
    if total == 0 {
        return (0, 0);
    }
    let ratio = attended as f64 / total as f64;
    if ratio + 1e-9 >= target {
        let max_total = (attended as f64 / target).floor() as u32;
        (max_total.saturating_sub(total), 0)
    } else {
        let needed = ((target * total as f64 - attended as f64) / (1.0 - target)).ceil() as u32;
        (0, needed.max(1))
    }
}

/// Parses a raw course unit name (e.g. `"Maths I Lab 1 - D"` or `"PSP - D"`)
/// into `(grouped_base_name, component_label)`.
pub fn parse_course_unit(name: &str) -> (String, String) {
    let raw = name.trim();
    let plain_base = Regex::new(SECTION_STRIP_REGEX)
        .ok()
        .and_then(|re| re.captures(raw))
        .and_then(|caps| caps.get(1))
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_else(|| raw.to_string());

    let markers_pat = PRACTICAL_MARKERS
        .iter()
        .map(|m| regex::escape(m))
        .collect::<Vec<_>>()
        .join("|");
    let practical_pat = format!(r"(?i)^(.*?)\s*[-–—:]?\s*\b({})\b\s*(\d*)\s*$", markers_pat);

    if let Ok(re) = Regex::new(&practical_pat) {
        if let Some(caps) = re.captures(&plain_base) {
            let base = caps
                .get(1)
                .map(|m| m.as_str().split_whitespace().collect::<Vec<_>>().join(" "))
                .unwrap_or_default();
            if !base.is_empty() {
                let marker = caps.get(2).map(|m| m.as_str()).unwrap_or("Lab");
                let idx = caps.get(3).map(|m| m.as_str()).unwrap_or("");
                let comp = if idx.is_empty() {
                    marker.to_string()
                } else {
                    format!("{} {}", marker, idx)
                };
                return (base, comp);
            }
        }
    }

    let normalized = plain_base.split_whitespace().collect::<Vec<_>>().join(" ");
    (normalized, "Lecture".to_string())
}

pub async fn fetch_attendance_report(
    client: &NewtonClient,
    target_opt: Option<f64>,
    course_filter: Option<&str>,
) -> Result<AttendanceReport> {
    let target = target_opt
        .map(normalize_target)
        .unwrap_or(DEFAULT_ATTENDANCE_TARGET);
    let enrolled = client.get_applied_courses().await?;

    let mut grouped: BTreeMap<String, (String, u32, u32, Vec<ComponentAttendance>)> =
        BTreeMap::new();

    for c in enrolled {
        let units: Vec<(String, String)> = match client.get_learning_courses(&c.hash).await {
            Ok(subs) if !subs.is_empty() => subs
                .into_iter()
                .map(|sub| {
                    let name = sub
                        .short_display_name
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| {
                            if sub.title.is_empty() {
                                sub.hash.clone()
                            } else {
                                sub.title.clone()
                            }
                        });
                    (sub.hash, name)
                })
                .collect(),
            _ => {
                let raw_name = if c.title.is_empty() {
                    c.hash.clone()
                } else {
                    c.title.clone()
                };
                vec![(c.hash.clone(), raw_name)]
            }
        };

        for (unit_hash, raw_name) in units {
            let (base_name, comp_label) = parse_course_unit(&raw_name);
            let alias = shorten_course_name(&base_name);

            if let Some(filter) = course_filter {
                let f = filter.trim().to_lowercase();
                if !raw_name.to_lowercase().contains(&f)
                    && !alias.to_lowercase().contains(&f)
                    && !base_name.to_lowercase().contains(&f)
                {
                    continue;
                }
            }

            let url_path = format!("/api/v2/course/h/{}/self_performance/", unit_hash);
            if let Ok(val) = client.get_json::<serde_json::Value>(&url_path).await {
                let attended = val
                    .get("total_lectures_attended")
                    .or_else(|| val.get("attended_classes"))
                    .or_else(|| val.get("present_count"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32;
                let total = val
                    .get("total_lectures")
                    .or_else(|| val.get("total_classes"))
                    .or_else(|| val.get("total_count"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32;

                if total == 0 && attended == 0 {
                    continue;
                }

                let entry = grouped
                    .entry(alias.clone())
                    .or_insert((base_name, 0, 0, Vec::new()));
                entry.1 += attended;
                entry.2 += total;
                entry.3.push(ComponentAttendance {
                    label: comp_label,
                    attended,
                    total,
                });
            }
        }
    }

    let mut courses = Vec::new();
    let mut overall_attended = 0u32;
    let mut overall_total = 0u32;

    for (alias, (course_name, attended, total, components)) in grouped {
        overall_attended += attended;
        overall_total += total;
        let percentage = if total > 0 {
            (attended as f64 / total as f64) * 100.0
        } else {
            100.0
        };
        let (can_skip, classes_needed) = compute_skips_and_needed(attended, total, target);
        courses.push(CourseAttendanceSummary {
            course_name,
            alias,
            attended,
            total,
            percentage,
            can_skip,
            classes_needed,
            meets_target: (percentage / 100.0) + 1e-9 >= target,
            components,
        });
    }

    let overall_percentage = if overall_total > 0 {
        (overall_attended as f64 / overall_total as f64) * 100.0
    } else {
        100.0
    };
    let (overall_can_skip, overall_classes_needed) =
        compute_skips_and_needed(overall_attended, overall_total, target);

    Ok(AttendanceReport {
        target,
        overall_attended,
        overall_total,
        overall_percentage,
        overall_can_skip,
        overall_classes_needed,
        courses,
    })
}
