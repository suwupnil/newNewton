use anyhow::Result;
use clap::Args;
use comfy_table::{Cell, Color, Table};

use super::CliContext;
use crate::api::NewtonClient;
use crate::domain::attendance::fetch_attendance_report;

#[derive(Args, Debug, Clone, Default)]
pub struct AttendanceArgs {
    /// Target attendance ratio (e.g. 0.75, 0.80, 0.85, or 80)
    #[arg(long)]
    pub target: Option<f64>,

    /// Filter courses by name or alias
    #[arg(long)]
    pub course: Option<String>,

    /// Force refresh from Newton LMS
    #[arg(long)]
    pub refresh: bool,
}

pub async fn execute(args: AttendanceArgs, ctx: CliContext) -> Result<()> {
    let client = NewtonClient::new(ctx.config.clone())?;
    let target = args.target.unwrap_or(ctx.settings.attendance_target);
    let report = fetch_attendance_report(&client, Some(target), args.course.as_deref()).await?;

    if ctx.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    println!(
        "Attendance Summary (Target: {:.0}% | Overall: {}/{} = {:.1}%)",
        report.target * 100.0,
        report.overall_attended,
        report.overall_total,
        report.overall_percentage
    );

    let mut table = Table::new();
    table.set_header(vec!["Course", "Attended", "Percent", "Status"]);

    for c in &report.courses {
        let pct_str = format!("{:.1}%", c.percentage);
        let status_str = if c.meets_target {
            if c.can_skip > 0 {
                format!("Safe (can skip {})", c.can_skip)
            } else {
                "On Target".to_string()
            }
        } else {
            format!("Need {} more", c.classes_needed)
        };
        let status_cell = if c.meets_target {
            Cell::new(status_str).fg(Color::Green)
        } else {
            Cell::new(status_str).fg(Color::Red)
        };
        table.add_row(vec![
            Cell::new(&c.alias),
            Cell::new(format!("{}/{}", c.attended, c.total)),
            Cell::new(pct_str),
            status_cell,
        ]);
    }

    println!("{table}");
    Ok(())
}
