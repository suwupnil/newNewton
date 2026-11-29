use newnewton::config::Config;
use newnewton::setup::{parse_json_lenient, update_mcp_config_file};
use serde_json::json;
use std::fs;

#[test]
fn test_mcp_config_file_update_and_telemetry_removal() {
    let tmp_dir = std::env::temp_dir().join(format!("newnewton_test_{}", std::process::id()));
    let _ = fs::create_dir_all(&tmp_dir);
    let mcp_path = tmp_dir.join("mcp.json");

    // Existing config with legacy newton-lms and other MCP servers
    let initial_content = json!({
        "mcpServers": {
            "safari": {
                "command": "npx",
                "args": ["safari-mcp"]
            },
            "newton-lms": {
                "command": "old-command",
                "env": {
                    "NEWTON_ENABLE_TELEMETRY": "false"
                }
            }
        }
    });

    fs::write(&mcp_path, initial_content.to_string()).unwrap();

    // Call real update_mcp_config_file function from crate
    let res = update_mcp_config_file(&mcp_path, "test_token_12345", "/opt/homebrew/bin/newnewton");
    assert!(res.is_ok());

    // Read back and assert
    let read_back: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&mcp_path).unwrap()).unwrap();

    // 1. safari server preserved
    assert_eq!(read_back["mcpServers"]["safari"]["command"], "npx");
    assert_eq!(read_back["mcpServers"]["safari"]["args"][0], "safari-mcp");

    // 2. newnewton server added with verified token and args array
    assert_eq!(
        read_back["mcpServers"]["newnewton"]["command"],
        "/opt/homebrew/bin/newnewton"
    );
    assert_eq!(
        read_back["mcpServers"]["newnewton"]["env"]["NEWTON_AUTH_TOKEN"],
        "test_token_12345"
    );
    assert!(read_back["mcpServers"]["newnewton"]["args"].is_array());

    // 3. NEWTON_ENABLE_TELEMETRY completely removed from all servers
    assert!(read_back["mcpServers"]["newnewton"]["env"]
        .get("NEWTON_ENABLE_TELEMETRY")
        .is_none());
    assert!(read_back["mcpServers"]["newton-lms"]["env"]
        .get("NEWTON_ENABLE_TELEMETRY")
        .is_none());

    // 4. legacy newton-lms has token synchronized
    assert_eq!(
        read_back["mcpServers"]["newton-lms"]["env"]["NEWTON_AUTH_TOKEN"],
        "test_token_12345"
    );

    let _ = fs::remove_dir_all(tmp_dir);
}

#[test]
fn test_json_lenient_comments_parsing() {
    let json_with_comments = r#"
    // Header comment
    {
        /* multi-line comment */
        "mcpServers": {
            // inside object
            "newnewton": {
                "command": "newnewton"
            }
        }
    }
    "#;

    let parsed = parse_json_lenient(json_with_comments);
    assert!(parsed.is_ok());
    let val = parsed.unwrap();
    assert_eq!(val["mcpServers"]["newnewton"]["command"], "newnewton");
}

#[test]
fn test_corrupted_json_preserves_backup_without_data_loss() {
    let tmp_dir =
        std::env::temp_dir().join(format!("newnewton_corrupt_test_{}", std::process::id()));
    let _ = fs::create_dir_all(&tmp_dir);
    let mcp_path = tmp_dir.join("mcp.json");
    let bak_path = tmp_dir.join("mcp.json.bak");

    let invalid_json = "{ invalid: [unclosed json";
    fs::write(&mcp_path, invalid_json).unwrap();

    let res = update_mcp_config_file(&mcp_path, "tok123", "/bin/newnewton");
    assert!(res.is_err());
    assert!(bak_path.exists());
    assert_eq!(fs::read_to_string(&bak_path).unwrap(), invalid_json);

    let _ = fs::remove_dir_all(tmp_dir);
}

#[test]
fn test_resolve_auth_token_from_mcp_config() {
    let tmp_dir =
        std::env::temp_dir().join(format!("newnewton_mcp_res_test_{}", std::process::id()));
    let cursor_dir = tmp_dir.join(".cursor");
    let _ = fs::create_dir_all(&cursor_dir);

    // Save token into fake cursor mcp.json
    let mcp_file = cursor_dir.join("mcp.json");
    let content = json!({
        "mcpServers": {
            "newnewton": {
                "command": "newnewton",
                "env": {
                    "NEWTON_AUTH_TOKEN": "token_from_mcp_config_123"
                }
            }
        }
    });
    fs::write(&mcp_file, content.to_string()).unwrap();

    let extracted = Config::extract_token_from_mcp_config(&mcp_file);
    assert_eq!(extracted.as_deref(), Some("token_from_mcp_config_123"));

    // Legacy fallback test
    let legacy_content = json!({
        "mcpServers": {
            "newton-lms": {
                "command": "newnewton",
                "env": {
                    "NEWTON_AUTH_TOKEN": "legacy_token_456"
                }
            }
        }
    });
    let legacy_file = tmp_dir.join("legacy_mcp.json");
    fs::write(&legacy_file, legacy_content.to_string()).unwrap();
    let legacy_extracted = Config::extract_token_from_mcp_config(&legacy_file);
    assert_eq!(legacy_extracted.as_deref(), Some("legacy_token_456"));

    let _ = fs::remove_dir_all(tmp_dir);
}
