use anyhow::{Context, Result};
use std::io::IsTerminal;
use std::sync::Arc;

use newnewton::api::{JevClient, Judge0Client, NewtonClient, SupabaseClient, TelemetryClient};
use newnewton::config::Config;
use newnewton::mcp::server::McpServer;
use newnewton::setup;

fn print_help() {
    println!(
        r#"newNewton MCP Server — Newton School of Technology LMS MCP Server

USAGE:
    newnewton [OPTIONS] [SUBCOMMAND]

OPTIONS:
    -h, --help              Print this help information
    -V, --version           Print version information
    --token <AUTH_TOKEN>    Verify and configure Newton LMS auth-token directly

SUBCOMMANDS:
    setup [AUTH_TOKEN]      Run initial setup to verify and save auth-token
                            into MCP client environment blocks (Cursor, Claude Desktop, etc.)

FIRST-TIME USAGE:
    Run 'newnewton' in an interactive terminal. If no auth-token is configured,
    the setup wizard will prompt you to enter your token from the newNewton
    browser extension, verify it against Newton LMS, and save it in your MCP
    environment block.

    For AI agent / automated installation:
    newnewton setup <AUTH_TOKEN>
"#
    );
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();

    // Process CLI arguments if provided
    if args.len() > 1 {
        match args[1].as_str() {
            "-h" | "--help" | "help" => {
                print_help();
                return Ok(());
            }
            "-V" | "-v" | "--version" | "version" => {
                println!("newNewton MCP Server v{}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "setup" | "--setup" => {
                let token_arg = if args.len() > 2 {
                    Some(args[2].clone())
                } else {
                    None
                };
                setup::run_setup(token_arg)
                    .await
                    .map_err(|e| anyhow::anyhow!(e))?;
                return Ok(());
            }
            "--token" => {
                if args.len() < 3 {
                    eprintln!("Error: --token requires an auth-token argument.");
                    std::process::exit(1);
                }
                setup::run_setup(Some(args[2].clone()))
                    .await
                    .map_err(|e| anyhow::anyhow!(e))?;
                return Ok(());
            }
            _ => {}
        }
    }

    // Attempt to load existing authentication token
    let auth_token = match Config::resolve_auth_token() {
        Ok(token) => token,
        Err(_) => {
            // First time running with no token configured!
            if std::io::stdin().is_terminal() {
                eprintln!("[newnewton] No Newton auth-token configured. Launching first-time setup...");
                let token = setup::run_setup(None)
                    .await
                    .map_err(|e| anyhow::anyhow!(e))?;
                eprintln!("\n[newnewton] Starting MCP Server stdio JSON-RPC loop...");
                token
            } else {
                eprintln!("[newnewton] Error: Newton auth-token not found.");
                eprintln!(
                    "[newnewton] Please run 'newnewton' in your terminal once to complete initial setup,"
                );
                eprintln!(
                    "[newnewton] or set NEWTON_AUTH_TOKEN in your MCP client's environment block."
                );
                std::process::exit(1);
            }
        }
    };

    // Load full server configuration with verified auth token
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
