use anyhow::{anyhow, bail, Result};
use clap::Args;
use serde_json::json;

use super::CliContext;
use crate::config::extract_clean_auth_token;
use crate::setup;

#[derive(Args, Debug, Clone, Default)]
pub struct SetupArgs {
    /// Newton LMS auth token (prompts interactively if omitted)
    #[arg(id = "setup_token", value_name = "AUTH_TOKEN")]
    pub token: Option<String>,
}

#[derive(Args, Debug, Clone, Default)]
pub struct ConfigArgs {
    /// Show current configuration and settings
    #[arg(long)]
    pub show: bool,
}

#[derive(Args, Debug, Clone, Default)]
pub struct CacheArgs {
    /// Clear cached files
    #[arg(long)]
    pub clear: bool,
}

pub async fn execute_setup(args: SetupArgs, ctx: CliContext) -> Result<()> {
    let provided = args.token.or(ctx.token_override);

    if ctx.json {
        let raw = provided.ok_or_else(|| {
            anyhow!("--json setup requires an auth token argument or --token <AUTH_TOKEN>.")
        })?;
        let token = extract_clean_auth_token(&raw);
        if token.is_empty() {
            bail!("Provided auth token is empty or malformed.");
        }
        let profile = setup::verify_auth_token(&token, &ctx.config.lms_base_url)
            .await
            .map_err(|e| anyhow!(e))?;
        let configured_paths = setup::save_to_mcp_configs(&token).map_err(|e| anyhow!(e))?;
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "verified": true,
                "username": profile.username,
                "display_name": profile.display_name(),
                "email": profile.email,
                "configured_paths": configured_paths,
            }))?
        );
        return Ok(());
    }

    setup::run_setup(provided)
        .await
        .map_err(|e| anyhow!(e))?;
    Ok(())
}

pub async fn execute_whoami(_ctx: CliContext) -> Result<()> {
    bail!("'newnewton whoami' is not yet implemented (scheduled for Milestone M3).")
}

pub async fn execute_status(_ctx: CliContext) -> Result<()> {
    bail!("'newnewton status' is not yet implemented (scheduled for Milestone M3).")
}

pub async fn execute_config(_args: ConfigArgs, _ctx: CliContext) -> Result<()> {
    bail!("'newnewton config' is not yet implemented (scheduled for Milestone M3).")
}

pub async fn execute_cache(_args: CacheArgs, _ctx: CliContext) -> Result<()> {
    bail!("'newnewton cache' is not yet implemented (scheduled for Milestone M3).")
}
