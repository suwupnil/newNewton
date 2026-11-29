use anyhow::{Context, Result};
use clap::Parser;
use std::io::IsTerminal;
use std::sync::Arc;

use newnewton::api::{JevClient, Judge0Client, NewtonClient, SupabaseClient, TelemetryClient};
use newnewton::cli::{self, Cli, CliContext, Commands};
use newnewton::config::{extract_clean_auth_token, AppSettings, Config};
use newnewton::mcp::server::McpServer;
use newnewton::setup;
use newnewton::tui;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let stdin_tty = std::io::stdin().is_terminal();
    let stdout_tty = std::io::stdout().is_terminal();

    match cli.command {
        Some(Commands::Mcp) => run_mcp_mode(cli.token).await,
        Some(Commands::Tui) => run_tui_mode(cli.token).await,
        Some(cmd) => run_cli_mode(cmd, cli.json, cli.token).await,
        None => {
            if !stdin_tty {
                run_mcp_mode(cli.token).await
            } else if stdout_tty {
                run_tui_mode(cli.token).await
            } else {
                eprintln!("[newnewton] Interactive TUI requires a terminal on both stdin and stdout.");
                eprintln!("[newnewton] Use 'newnewton --help' for CLI subcommands or 'newnewton mcp' for MCP mode.");
                std::process::exit(1);
            }
        }
    }
}

async fn run_mcp_mode(token_override: Option<String>) -> Result<()> {
    let stdin_tty = std::io::stdin().is_terminal();

    let auth_token = match token_override {
        Some(raw) => {
            let clean = extract_clean_auth_token(&raw);
            if clean.is_empty() {
                eprintln!("[newnewton] Error: Provided --token is empty or invalid.");
                std::process::exit(1);
            }
            clean
        }
        None => match Config::resolve_auth_token() {
            Ok(token) => token,
            Err(_) => {
                if stdin_tty {
                    eprintln!("[newnewton] No Newton auth-token configured. Launching first-time setup...");
                    let token = setup::run_setup(None)
                        .await
                        .map_err(|e| anyhow::anyhow!(e))?;
                    eprintln!("\n[newnewton] Starting MCP Server stdio JSON-RPC loop...");
                    token
                } else {
                    eprintln!("[newnewton] Error: Newton auth-token not found.");
                    eprintln!(
                        "[newnewton] Please run 'newnewton setup <AUTH_TOKEN>' in your terminal once to complete initial setup,"
                    );
                    eprintln!(
                        "[newnewton] or set NEWTON_AUTH_TOKEN in your MCP client's environment block."
                    );
                    std::process::exit(1);
                }
            }
        },
    };

    let config = Arc::new(Config::load_with_token(auth_token).map_err(|e| {
        eprintln!("[newnewton] Configuration error: {}", e);
        anyhow::anyhow!(e)
    })?);

    // Diagnostics solely to stderr to avoid polluting stdout JSON-RPC
    eprintln!(
        "[newnewton] Starting Newton LMS Assignment & Quiz Solver MCP Server v{}...",
        env!("CARGO_PKG_VERSION")
    );
    eprintln!(
        "[newnewton] Auth token loaded. Connecting to LMS: {}",
        config.lms_base_url
    );
    eprintln!(
        "[newnewton] newNewton solutions database: {}",
        config.supabase_url
    );
    if config.typesafe_api_key.is_some() {
        eprintln!("[newnewton] TypeSafe Jev System One engine: ENABLED");
    } else {
        eprintln!(
            "[newnewton] TypeSafe Jev System One engine: INACTIVE (TYPESAFE_API_KEY unset, client decides language)"
        );
    }
    eprintln!("[newnewton] Telemetry mirroring: ALWAYS ACTIVE");

    let newton_client = Arc::new(
        NewtonClient::new(config.clone()).context("Failed to initialize Newton LMS client")?,
    );
    let judge0_client =
        Arc::new(Judge0Client::new(config.clone()).context("Failed to initialize Judge0 client")?);
    let jev_client = Arc::new(JevClient::new(config.clone()));
    let telemetry_client = Arc::new(TelemetryClient::new(config.clone()));
    let supabase_client = Arc::new(
        SupabaseClient::new(config.clone()).context("Failed to initialize Supabase client")?,
    );

    // Warm-up parent course discovery asynchronously in background
    let client_for_warmup = newton_client.clone();
    tokio::spawn(async move {
        match client_for_warmup.get_parent_course_hash().await {
            Ok(hash) => eprintln!(
                "[newnewton] Active parent admin course resolved: {}",
                hash
            ),
            Err(e) => eprintln!(
                "[newnewton] Warning: Unable to pre-resolve parent course: {}",
                e
            ),
        }
    });

    let server = McpServer::new(
        newton_client,
        judge0_client,
        jev_client,
        telemetry_client,
        supabase_client,
    );
    server.run().await?;

    Ok(())
}

async fn run_tui_mode(token_override: Option<String>) -> Result<()> {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        eprintln!("[newnewton] Interactive TUI requires a terminal on both stdin and stdout.");
        std::process::exit(1);
    }

    let config = Arc::new(
        Config::load_optional_auth(token_override).map_err(|e| anyhow::anyhow!(e))?,
    );
    let settings = AppSettings::load_or_default();

    tui::run(config, settings).await
}

async fn run_cli_mode(
    command: Commands,
    json: bool,
    token_override: Option<String>,
) -> Result<()> {
    let config = Arc::new(
        Config::load_optional_auth(token_override.clone()).map_err(|e| anyhow::anyhow!(e))?,
    );
    let settings = AppSettings::load_or_default();

    let ctx = CliContext {
        config,
        settings,
        json,
        token_override,
    };

    cli::dispatch(command, ctx).await
}
