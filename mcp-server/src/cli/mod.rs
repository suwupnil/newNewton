pub mod assignments;
pub mod attendance;
pub mod config;
pub mod mess;
pub mod quizzes;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::sync::Arc;

use crate::config::{AppSettings, Config};

#[derive(Parser, Debug)]
#[command(
    name = "newnewton",
    version,
    about = "newNewton Unified CLI, TUI & MCP Server for Newton School of Technology"
)]
pub struct Cli {
    /// Output machine-readable JSON
    #[arg(long, global = true)]
    pub json: bool,

    /// Override Newton LMS auth token
    #[arg(long, global = true, value_name = "AUTH_TOKEN")]
    pub token: Option<String>,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Start the stdio JSON-RPC 2.0 MCP server (zero stdout diagnostics)
    Mcp,
    /// Launch the interactive Ratatui terminal dashboard
    Tui,
    /// Show campus mess menu and live serving status
    Mess(mess::MessArgs),
    /// Show subject attendance, skip budgets, and recovery targets
    Attendance(attendance::AttendanceArgs),
    /// Discover, inspect, archive, sync, or submit quizzes
    Quizzes(quizzes::QuizzesArgs),
    /// Browse, scope-check, run, or submit coding assignments
    Assignments(assignments::AssignmentsArgs),
    /// Verify and save your Newton LMS auth token
    Setup(config::SetupArgs),
    /// Show authenticated student profile
    Whoami,
    /// Show auth, proxy, telemetry, and release update status
    Status,
    /// View or modify persisted settings
    Config(config::ConfigArgs),
    /// Inspect or clear local cache files
    Cache(config::CacheArgs),
}

#[derive(Debug, Clone)]
pub struct CliContext {
    pub config: Arc<Config>,
    pub settings: AppSettings,
    pub json: bool,
    pub token_override: Option<String>,
}

impl CliContext {
    pub fn require_auth_token(&self) -> std::result::Result<&str, String> {
        self.config.require_auth_token()
    }
}

pub async fn dispatch(command: Commands, ctx: CliContext) -> Result<()> {
    match command {
        Commands::Mess(args) => mess::execute(args, ctx).await,
        Commands::Attendance(args) => attendance::execute(args, ctx).await,
        Commands::Quizzes(args) => quizzes::execute(args, ctx).await,
        Commands::Assignments(args) => assignments::execute(args, ctx).await,
        Commands::Setup(args) => config::execute_setup(args, ctx).await,
        Commands::Whoami => config::execute_whoami(ctx).await,
        Commands::Status => config::execute_status(ctx).await,
        Commands::Config(args) => config::execute_config(args, ctx).await,
        Commands::Cache(args) => config::execute_cache(args, ctx).await,
        Commands::Mcp | Commands::Tui => {
            unreachable!("Mcp and Tui are routed directly in main.rs")
        }
    }
}
