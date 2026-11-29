use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::process::Output;

pub fn stdout_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

pub fn stderr_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

pub fn assert_exit_success(out: &Output, label: &str) -> Result<()> {
    if !out.status.success() {
        bail!(
            "{} expected exit 0, got {:?}.\nSTDOUT:\n{}\nSTDERR:\n{}",
            label,
            out.status.code(),
            stdout_str(out),
            stderr_str(out)
        );
    }
    Ok(())
}

pub fn assert_exit_failure(out: &Output, label: &str) -> Result<()> {
    if out.status.success() {
        bail!(
            "{} expected non-zero exit code, got 0.\nSTDOUT:\n{}\nSTDERR:\n{}",
            label,
            stdout_str(out),
            stderr_str(out)
        );
    }
    Ok(())
}

/// Strictly parses stdout as a single JSON Value when `--json` is passed.
/// Fails if stdout is empty or contains extra non-JSON banner/diagnostic lines.
pub fn parse_json_stdout(out: &Output, label: &str) -> Result<Value> {
    assert_exit_success(out, label)?;
    let raw = stdout_str(out);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("{} produced empty stdout (expected JSON)", label);
    }
    serde_json::from_str::<Value>(trimmed).with_context(|| {
        format!(
            "{} stdout is not valid pure JSON:\n{}\nSTDERR:\n{}",
            label,
            raw,
            stderr_str(out)
        )
    })
}

/// Looks up the first matching key (supporting snake_case / camelCase variants).
pub fn get_field<'a>(val: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    let obj = val.as_object()?;
    for &k in keys {
        if let Some(v) = obj.get(k) {
            return Some(v);
        }
    }
    None
}

pub fn get_str<'a>(val: &'a Value, keys: &[&str]) -> Option<&'a str> {
    get_field(val, keys).and_then(|v| v.as_str())
}

pub fn get_i64(val: &Value, keys: &[&str]) -> Option<i64> {
    get_field(val, keys).and_then(|v| v.as_i64())
}

pub fn get_f64(val: &Value, keys: &[&str]) -> Option<f64> {
    get_field(val, keys).and_then(|v| v.as_f64())
}

pub fn get_bool(val: &Value, keys: &[&str]) -> Option<bool> {
    get_field(val, keys).and_then(|v| v.as_bool())
}

/// Extracts an array either from root `Value::Array` or from one of the candidate keys.
pub fn extract_array<'a>(val: &'a Value, keys: &[&str]) -> Option<&'a Vec<Value>> {
    if let Some(arr) = val.as_array() {
        return Some(arr);
    }
    for &k in keys {
        if let Some(arr) = val.get(k).and_then(|v| v.as_array()) {
            return Some(arr);
        }
    }
    None
}

/// Finds an object in a JSON array where any candidate label key contains `needle` (case-insensitive).
pub fn find_item_by_text<'a>(
    items: &'a [Value],
    label_keys: &[&str],
    needle: &str,
) -> Option<&'a Value> {
    let needle_low = needle.to_lowercase();
    items.iter().find(|item| {
        label_keys.iter().any(|&k| {
            item.get(k)
                .and_then(|v| v.as_str())
                .map(|s| s.to_lowercase().contains(&needle_low))
                .unwrap_or(false)
        })
    })
}

/// Extracts the parsed JSON payload inside an MCP `tools/call` response (`result.content[0].text`).
pub fn extract_mcp_tool_json(resp: &Value) -> Result<(bool, Value)> {
    if let Some(err) = resp.get("error") {
        bail!("JSON-RPC error returned: {}", err);
    }
    let result = resp.get("result").context("Missing result in MCP response")?;
    let is_error = result
        .get("isError")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let text = result
        .get("content")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|item| item.get("text"))
        .and_then(|t| t.as_str())
        .context("Missing result.content[0].text in MCP response")?;
    let parsed = serde_json::from_str::<Value>(text)
        .unwrap_or_else(|_| Value::String(text.to_string()));
    Ok((is_error, parsed))
}
