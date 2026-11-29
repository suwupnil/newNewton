use anyhow::Result;
use clap::Args;
use comfy_table::{Cell, Color, Table};
use serde_json::json;
use std::sync::Arc;

use super::CliContext;
use crate::api::{NewtonClient, SupabaseClient};
use crate::mcp::protocol::ToolContent;
use crate::tools::pending_quizzes::{self, PendingQuizzesResult};

#[derive(Args, Debug, Clone, Default)]
pub struct QuizzesArgs {
    /// Force refresh from Newton LMS and solution database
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

pub async fn execute(_args: QuizzesArgs, ctx: CliContext) -> Result<()> {
    let newton_client = Arc::new(NewtonClient::new(ctx.config.clone())?);
    let supabase_client = Arc::new(SupabaseClient::new(ctx.config.clone())?);

    let res = pending_quizzes::execute(&newton_client, &supabase_client, json!({})).await;
    let text = extract_text(&res.content);
    if res.is_error {
        anyhow::bail!("{}", text);
    }

    if ctx.json {
        println!("{}", text);
        return Ok(());
    }

    let parsed: PendingQuizzesResult = serde_json::from_str(text)?;
    println!(
        "Pending Quizzes ({} total | {} with newNewton solutions)",
        parsed.total_pending_quizzes, parsed.solvable_by_solutions_count
    );

    let mut table = Table::new();
    table.set_header(vec!["Title", "Status", "Solutions", "Deadline", "Hash"]);

    for q in &parsed.quizzes {
        let sol_cell = if q.has_solution {
            Cell::new("Available").fg(Color::Green)
        } else {
            Cell::new("LLM Solve").fg(Color::Yellow)
        };
        table.add_row(vec![
            Cell::new(&q.title),
            Cell::new(&q.attempt_status),
            sol_cell,
            Cell::new(q.deadline.as_deref().unwrap_or("—")),
            Cell::new(&q.assessment_hash),
        ]);
    }

    println!("{table}");
    Ok(())
}
