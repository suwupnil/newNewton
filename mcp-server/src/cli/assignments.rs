use anyhow::Result;
use clap::Args;
use comfy_table::{Cell, Color, Table};
use serde_json::json;
use std::sync::Arc;

use super::CliContext;
use crate::api::NewtonClient;
use crate::mcp::protocol::ToolContent;
use crate::tools::pending_assignments;

#[derive(Args, Debug, Clone, Default)]
pub struct AssignmentsArgs {
    /// Force refresh from Newton LMS
    #[arg(long)]
    pub refresh: bool,
}

fn extract_text(content: &[ToolContent]) -> &str {
    content
        .first()
        .map(|c| match c {
            ToolContent::Text { text } => text.as_str(),
        })
        .unwrap_or("{}")
}

pub async fn execute(_args: AssignmentsArgs, ctx: CliContext) -> Result<()> {
    let newton_client = Arc::new(NewtonClient::new(ctx.config.clone())?);
    let res = pending_assignments::execute(&newton_client, json!({})).await;
    let text = extract_text(&res.content);
    if res.is_error {
        anyhow::bail!("{}", text);
    }

    if ctx.json {
        println!("{}", text);
        return Ok(());
    }

    let parsed: serde_json::Value = serde_json::from_str(text)?;
    let assignments = parsed
        .get("assignments")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    println!("Pending Assignments ({} found)", assignments.len());
    let mut table = Table::new();
    table.set_header(vec!["Title", "Status", "Deadline", "Hash"]);

    for a in &assignments {
        let title = a
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Untitled");
        let status = a
            .get("attempt_status")
            .or_else(|| a.get("status"))
            .and_then(|v| v.as_str())
            .unwrap_or("PENDING");
        let deadline = a.get("deadline").and_then(|v| v.as_str()).unwrap_or("—");
        let hash = a.get("hash").and_then(|v| v.as_str()).unwrap_or("—");
        let status_cell = if status.eq_ignore_ascii_case("SOLVED") {
            Cell::new(status).fg(Color::Green)
        } else {
            Cell::new(status).fg(Color::Yellow)
        };
        table.add_row(vec![
            Cell::new(title),
            status_cell,
            Cell::new(deadline),
            Cell::new(hash),
        ]);
    }

    println!("{table}");
    Ok(())
}
