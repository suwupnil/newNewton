use clap::{CommandFactory, Parser};
use newnewton::cli::{Cli, Commands};
use newnewton::config::{extract_clean_auth_token, AppSettings, Config, ThemeMode};
use newnewton::generated_specs;
use newnewton::setup;
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

static ENV_LOCK: Mutex<()> = Mutex::new(());

struct EnvGuard {
    saved: Vec<(String, Option<String>)>,
}

impl EnvGuard {
    fn new(keys: &[&str]) -> Self {
        let saved = keys
            .iter()
            .map(|k| ((*k).to_string(), std::env::var(k).ok()))
            .collect();
        Self { saved }
    }

    fn set(&self, key: &str, val: &str) {
        std::env::set_var(key, val);
    }

    fn remove(&self, key: &str) {
        std::env::remove_var(key);
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (k, v) in &self.saved {
            match v {
                Some(val) => std::env::set_var(k, val),
                None => std::env::remove_var(k),
            }
        }
    }
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let unique = format!(
            "{}_{}_{}",
            prefix,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let dir = std::env::temp_dir().join(unique);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn test_extract_clean_auth_token_variants() {
    assert_eq!(extract_clean_auth_token(""), "");
    assert_eq!(extract_clean_auth_token("   \n\t  "), "");
    assert_eq!(extract_clean_auth_token("null"), "");
    assert_eq!(extract_clean_auth_token("UNDEFINED"), "");

    assert_eq!(
        extract_clean_auth_token("eyJhbGciOiJIUzI1NiJ9.abc"),
        "eyJhbGciOiJIUzI1NiJ9.abc"
    );
    assert_eq!(extract_clean_auth_token("  Bearer   tok_123  "), "tok_123");
    assert_eq!(extract_clean_auth_token("bearer\ttok_456"), "tok_456");
    assert_eq!(
        extract_clean_auth_token("\"Bearer tok_quoted\""),
        "tok_quoted"
    );
    assert_eq!(
        extract_clean_auth_token("'bearer tok_single'"),
        "tok_single"
    );
    assert_eq!(
        extract_clean_auth_token("Bearer \"tok_inner_q\""),
        "tok_inner_q"
    );

    assert_eq!(
        extract_clean_auth_token(r#"{"token":"Bearer obj_tok_1"}"#),
        "obj_tok_1"
    );
    assert_eq!(
        extract_clean_auth_token(r#"{"access_token":"obj_tok_2"}"#),
        "obj_tok_2"
    );
    assert_eq!(
        extract_clean_auth_token(r#"{"authToken":"Bearer obj_tok_3"}"#),
        "obj_tok_3"
    );
    assert_eq!(
        extract_clean_auth_token(r#"{"auth_token":"obj_tok_4"}"#),
        "obj_tok_4"
    );

    // Nested stringified JSON
    assert_eq!(
        extract_clean_auth_token(r#""{\"token\":\"Bearer nested_123\"}""#),
        "nested_123"
    );
    assert_eq!(
        extract_clean_auth_token(r#"{"token":"{\"access_token\":\"Bearer deep_456\"}"}"#),
        "deep_456"
    );

    // Empty / non-token JSON values must yield empty string
    assert_eq!(extract_clean_auth_token("{}"), "");
    assert_eq!(extract_clean_auth_token(r#"{"foo":"bar"}"#), "");
    assert_eq!(extract_clean_auth_token(r#"{"token":null}"#), "");
    assert_eq!(extract_clean_auth_token("[1, 2, 3]"), "");
    assert_eq!(extract_clean_auth_token("true"), "");

    // Bare / empty Bearer inputs must unwrap to empty string without corrupting "bearer*" tokens
    assert_eq!(extract_clean_auth_token("Bearer"), "");
    assert_eq!(extract_clean_auth_token("Bearer   "), "");
    assert_eq!(extract_clean_auth_token("bearer\t\n"), "");
    assert_eq!(extract_clean_auth_token(r#""Bearer""#), "");
    assert_eq!(extract_clean_auth_token(r#"{"token":"Bearer   "}"#), "");
    assert_eq!(extract_clean_auth_token("bearertoken123"), "bearertoken123");

    // Nested non-stringified JSON object under token keys
    assert_eq!(
        extract_clean_auth_token(r#"{"token":{"access_token":"nested_obj_tok"}}"#),
        "nested_obj_tok"
    );
    assert_eq!(
        extract_clean_auth_token(r#"{"token":{"access_token":"Bearer   "}}"#),
        ""
    );
    assert_eq!(
        extract_clean_auth_token(r#"{"token":{"authToken":{"token":"Bearer deep_obj_tok"}}}"#),
        "deep_obj_tok"
    );

    // Malformed JS object snippet fallback
    assert_eq!(
        extract_clean_auth_token("{token: 'Bearer malformed_tok'}"),
        "malformed_tok"
    );
    assert_eq!(
        extract_clean_auth_token(r#"authToken: "abc_999""#),
        "abc_999"
    );
    assert_eq!(extract_clean_auth_token(r#"token: """#), "");
    assert_eq!(extract_clean_auth_token("token: ''"), "");
    assert_eq!(extract_clean_auth_token(r#"token : "abc_sp""#), "abc_sp");

    // Mixed-case JSON keys (canonical exact match checked first, then ASCII case-insensitive)
    assert_eq!(
        extract_clean_auth_token(r#"{"Token":"mixed_tok"}"#),
        "mixed_tok"
    );
    assert_eq!(
        extract_clean_auth_token(r#"{"ACCESS_TOKEN":"upper_tok"}"#),
        "upper_tok"
    );
    assert_eq!(
        extract_clean_auth_token(r#"{"Auth_Token":{"Access_Token":"Bearer deep_mixed"}}"#),
        "deep_mixed"
    );
    assert_eq!(
        extract_clean_auth_token(r#"{"Token":"wrong","token":"canonical_wins"}"#),
        "canonical_wins"
    );

    // Unquoted Bearer <token> in malformed KV snippets
    assert_eq!(
        extract_clean_auth_token("token: Bearer real_tok"),
        "real_tok"
    );
    assert_eq!(
        extract_clean_auth_token("{token: Bearer real_tok}"),
        "real_tok"
    );
    assert_eq!(extract_clean_auth_token("token: Bearer   "), "");
    assert_eq!(extract_clean_auth_token("{token: Bearer}"), "");
    assert_eq!(extract_clean_auth_token("{token: Bearer   }"), "");

    // Escaped quotes in malformed KV stringified JSON
    assert_eq!(
        extract_clean_auth_token(r#"token: "{\"token\":\"inner_tok\"}""#),
        "inner_tok"
    );
    assert_eq!(
        extract_clean_auth_token(r#"token: '{\"token\":\"inner_single_tok\"}'"#),
        "inner_single_tok"
    );
    assert_eq!(
        extract_clean_auth_token(r#"{token: "{\"Token\":\"Bearer inner_mixed\"}"}"#),
        "inner_mixed"
    );

    // Opaque tokens containing "token:" must stay intact
    assert_eq!(
        extract_clean_auth_token("eyJhbGciOiJIUzI1NiJ9.token:123.sig"),
        "eyJhbGciOiJIUzI1NiJ9.token:123.sig"
    );
    assert_eq!(
        extract_clean_auth_token("my_token:abc123"),
        "my_token:abc123"
    );
    assert_eq!(
        extract_clean_auth_token("Bearer my_token:abc123"),
        "my_token:abc123"
    );
}

#[test]
fn test_app_settings_defaults_and_roundtrip() {
    let tmp = TempDirGuard::new("newnewton_settings");
    let settings_path = tmp.0.join("nested").join("settings.json");

    // Non-existent file yields defaults matching generated_specs
    let defaults = AppSettings::load_from(&settings_path).unwrap();
    assert!(
        (defaults.attendance_target - generated_specs::DEFAULT_ATTENDANCE_TARGET).abs() < 1e-12
    );
    assert!(!defaults.lazy_submit_enabled);
    assert!(
        (defaults.lazy_base_delay_sec - generated_specs::DEFAULT_LAZY_BASE_DELAY_SEC).abs() < 1e-12
    );
    assert!(
        (defaults.lazy_max_jitter_sec - generated_specs::DEFAULT_LAZY_MAX_JITTER_SEC).abs() < 1e-12
    );
    assert_eq!(defaults.theme, ThemeMode::Dark);
    assert_eq!(defaults.parent_course_hash, None);
    assert_eq!(defaults.default_language_id, None);

    let custom = AppSettings {
        attendance_target: 0.85,
        lazy_submit_enabled: true,
        lazy_base_delay_sec: 45.0,
        lazy_max_jitter_sec: 15.0,
        theme: ThemeMode::Ansi,
        parent_course_hash: Some("course_xyz".to_string()),
        default_language_id: Some(71),
    };
    custom.save_to(&settings_path).unwrap();

    let reloaded = AppSettings::load_from(&settings_path).unwrap();
    assert_eq!(reloaded, custom);
}

#[test]
fn test_newton_config_dir_isolation_and_permissions() {
    let _lock = ENV_LOCK.lock().unwrap();
    let guard = EnvGuard::new(&["NEWTON_CONFIG_DIR", "NEWTON_AUTH_TOKEN", "HOME"]);

    let fake_home = TempDirGuard::new("newnewton_fake_home");
    let isolated_cfg = TempDirGuard::new("newnewton_isolated_cfg");

    // Seed fake_home with host-like MCP & auth.key credentials
    let cursor_dir = fake_home.0.join(".cursor");
    fs::create_dir_all(&cursor_dir).unwrap();
    let cursor_mcp = cursor_dir.join("mcp.json");
    let cursor_initial = json!({
        "mcpServers": {
            "newnewton": {
                "command": "newnewton",
                "env": {
                    "NEWTON_AUTH_TOKEN": "host_cursor_secret"
                }
            }
        }
    });
    fs::write(
        &cursor_mcp,
        serde_json::to_string_pretty(&cursor_initial).unwrap(),
    )
    .unwrap();

    let host_newton_dir = fake_home.0.join(".config").join("newton");
    fs::create_dir_all(&host_newton_dir).unwrap();
    fs::write(host_newton_dir.join("auth.key"), "host_key_secret\n").unwrap();

    guard.set("HOME", fake_home.0.to_str().unwrap());
    guard.set("NEWTON_CONFIG_DIR", isolated_cfg.0.to_str().unwrap());
    guard.remove("NEWTON_AUTH_TOKEN");

    // 1. Must NOT leak host_cursor_secret or host_key_secret when NEWTON_CONFIG_DIR is empty
    assert!(Config::resolve_auth_token().is_err());

    // 2. Paths resolve under NEWTON_CONFIG_DIR
    assert_eq!(Config::config_dir().unwrap(), isolated_cfg.0);
    assert_eq!(
        Config::auth_key_path().unwrap(),
        isolated_cfg.0.join("auth.key")
    );
    assert_eq!(
        Config::settings_path().unwrap(),
        isolated_cfg.0.join("settings.json")
    );
    assert_eq!(
        Config::cache_file("menu.json").unwrap(),
        isolated_cfg.0.join("cache").join("menu.json")
    );

    // 3. save_to_mcp_configs writes ONLY <NEWTON_CONFIG_DIR>/auth.key and does not touch fake_home
    let saved_paths = setup::save_to_mcp_configs(r#"{"token":"Bearer isolated_tok_789"}"#).unwrap();
    assert_eq!(saved_paths.len(), 1);
    assert_eq!(
        saved_paths[0],
        isolated_cfg.0.join("auth.key").display().to_string()
    );
    assert_eq!(
        fs::read_to_string(isolated_cfg.0.join("auth.key")).unwrap(),
        "isolated_tok_789\n"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(isolated_cfg.0.join("auth.key"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }

    // Host cursor config remains untouched
    let cursor_after: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&cursor_mcp).unwrap()).unwrap();
    assert_eq!(
        cursor_after["mcpServers"]["newnewton"]["env"]["NEWTON_AUTH_TOKEN"],
        "host_cursor_secret"
    );

    // 4. resolve_auth_token now reads isolated auth.key
    assert_eq!(Config::resolve_auth_token().unwrap(), "isolated_tok_789");
}

#[test]
fn test_config_env_overrides_and_optional_auth() {
    let _lock = ENV_LOCK.lock().unwrap();
    let guard = EnvGuard::new(&[
        "NEWTON_CONFIG_DIR",
        "NEWTON_AUTH_TOKEN",
        "NEWTON_LMS_URL",
        "NEWTON_MESS_URL",
        "NEWTON_SUPABASE_URL",
        "SUPABASE_URL",
        "NEWTON_SUPABASE_ANON_KEY",
        "SUPABASE_ANON_KEY",
        "NEWTON_SUPABASE_EDGE_URL",
        "NEWTON_JUDGE0_URL",
        "NEWTON_JEV_URL",
        "TYPESAFE_JEV_URL",
        "NEWTON_GITHUB_RELEASES_URL",
        "NEWTON_PROXY_SECRET",
        "NEWTON_USER_AGENT",
        "NEWTON_PARENT_COURSE_HASH",
        "TYPESAFE_API_KEY",
    ]);

    let isolated_cfg = TempDirGuard::new("newnewton_env_cfg");
    guard.set("NEWTON_CONFIG_DIR", isolated_cfg.0.to_str().unwrap());
    guard.remove("NEWTON_AUTH_TOKEN");

    guard.set("NEWTON_LMS_URL", "http://127.0.0.1:4001/");
    guard.set("NEWTON_MESS_URL", "http://127.0.0.1:4002/");
    guard.set("NEWTON_SUPABASE_URL", "http://127.0.0.1:4003/");
    guard.set("NEWTON_SUPABASE_ANON_KEY", "anon_override");
    guard.set("NEWTON_SUPABASE_EDGE_URL", "http://127.0.0.1:4004/edge/");
    guard.set("NEWTON_JUDGE0_URL", "http://127.0.0.1:4005/");
    guard.set("NEWTON_JEV_URL", "http://127.0.0.1:4006/");
    guard.set(
        "NEWTON_GITHUB_RELEASES_URL",
        "http://127.0.0.1:4007/releases?per_page=1",
    );
    guard.set("NEWTON_PROXY_SECRET", "proxy_sec");
    guard.set("NEWTON_USER_AGENT", "CustomAgent/1.0");
    guard.set("NEWTON_PARENT_COURSE_HASH", "parent_123");
    guard.set("TYPESAFE_API_KEY", "jev_key_123");

    let cfg = Config::load_optional_auth(Some("Bearer tok_xyz".to_string())).unwrap();
    assert_eq!(cfg.auth_token, "tok_xyz");
    assert_eq!(cfg.require_auth_token().unwrap(), "tok_xyz");
    assert_eq!(cfg.lms_base_url, "http://127.0.0.1:4001");
    assert_eq!(cfg.mess_base_url, "http://127.0.0.1:4002");
    assert_eq!(cfg.supabase_url, "http://127.0.0.1:4003");
    assert_eq!(cfg.supabase_anon_key, "anon_override");
    assert_eq!(cfg.supabase_edge_url, "http://127.0.0.1:4004/edge");
    assert_eq!(cfg.judge0_base_url, "http://127.0.0.1:4005");
    assert_eq!(cfg.jev_base_url, "http://127.0.0.1:4006");
    assert_eq!(
        cfg.github_releases_url,
        "http://127.0.0.1:4007/releases?per_page=1"
    );
    assert_eq!(cfg.proxy_secret.as_deref(), Some("proxy_sec"));
    assert_eq!(cfg.user_agent, "CustomAgent/1.0");
    assert_eq!(cfg.parent_course_hash.as_deref(), Some("parent_123"));
    assert_eq!(cfg.typesafe_api_key.as_deref(), Some("jev_key_123"));

    // Legacy env fallback check when NEWTON_* variants are unset
    guard.remove("NEWTON_SUPABASE_URL");
    guard.remove("NEWTON_SUPABASE_ANON_KEY");
    guard.remove("NEWTON_JEV_URL");
    guard.set("SUPABASE_URL", "http://legacy-supa:54321/");
    guard.set("SUPABASE_ANON_KEY", "legacy_anon");
    guard.set("TYPESAFE_JEV_URL", "http://legacy-jev:8080/");

    let legacy_cfg = Config::load_optional_auth(None).unwrap();
    assert_eq!(legacy_cfg.auth_token, "");
    assert!(legacy_cfg.require_auth_token().is_err());
    assert_eq!(legacy_cfg.supabase_url, "http://legacy-supa:54321");
    assert_eq!(legacy_cfg.supabase_anon_key, "legacy_anon");
    assert_eq!(legacy_cfg.jev_base_url, "http://legacy-jev:8080");

    // Empty / bare Bearer explicit token overrides must error
    assert!(Config::load_optional_auth(Some("   ".to_string())).is_err());
    assert!(Config::load_optional_auth(Some("Bearer   ".to_string())).is_err());
    assert!(Config::load_optional_auth(Some(r#"{"token":"Bearer"}"#.to_string())).is_err());

    // Bare Bearer in NEWTON_AUTH_TOKEN must not resolve as a valid token
    guard.set("NEWTON_AUTH_TOKEN", "Bearer   ");
    assert!(Config::resolve_auth_token().is_err());
}

#[test]
fn test_generated_specs_sanity() {
    assert_eq!(generated_specs::PORTAL_ORIGIN, "https://my.newtonschool.co");
    assert!(generated_specs::SUPABASE_URL.starts_with("https://"));
    assert!(!generated_specs::SUPABASE_ANON_KEY.is_empty());
    assert!(generated_specs::SUPABASE_EDGE_FUNCTION_URL.ends_with("/sync-quizzes"));
    assert_eq!(
        generated_specs::MENU_REMOTE_URL,
        "https://ru-print.vercel.app"
    );

    assert_eq!(generated_specs::MEAL_WINDOWS.len(), 4);
    assert_eq!(generated_specs::MEAL_WINDOWS[0].key, "breakfast");
    assert!(!generated_specs::COMMON_ITEMS.is_empty());
    assert!(!generated_specs::COMMON_KEYWORDS.is_empty());

    let fallback_menu: serde_json::Value =
        serde_json::from_str(generated_specs::FALLBACK_MENU_JSON).unwrap();
    for day in [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ] {
        assert!(fallback_menu.get(day).is_some(), "Missing day {}", day);
    }

    assert!((generated_specs::DEFAULT_ATTENDANCE_TARGET - 0.75).abs() < 1e-12);
    assert_eq!(
        generated_specs::ATTENDANCE_TARGET_PRESETS,
        &[0.75, 0.80, 0.85]
    );
    assert!(generated_specs::ATTENDANCE_EPSILON > 0.0);
    assert_eq!(generated_specs::MAX_CONCURRENT_REQUESTS, 4);
    assert!(!generated_specs::PRACTICAL_MARKERS.is_empty());
    assert!(regex::Regex::new(generated_specs::SECTION_STRIP_REGEX).is_ok());

    assert!(!generated_specs::COURSE_ALIASES.is_empty());
    assert!(!generated_specs::STOP_WORDS.is_empty());
    assert!((generated_specs::DEFAULT_LAZY_BASE_DELAY_SEC - 60.0).abs() < 1e-12);
    assert!((generated_specs::DEFAULT_LAZY_MAX_JITTER_SEC - 40.0).abs() < 1e-12);
    assert_eq!(generated_specs::THEME_DARK.bg_primary, (22, 25, 29));
}

#[test]
fn test_cli_try_parse_from_routing() {
    let bare = Cli::try_parse_from(["newnewton"]).unwrap();
    assert!(bare.command.is_none());
    assert!(!bare.json);
    assert!(bare.token.is_none());

    let mcp = Cli::try_parse_from(["newnewton", "mcp"]).unwrap();
    assert!(matches!(mcp.command, Some(Commands::Mcp)));

    let tui = Cli::try_parse_from(["newnewton", "tui"]).unwrap();
    assert!(matches!(tui.command, Some(Commands::Tui)));

    let mess = Cli::try_parse_from([
        "newnewton",
        "--json",
        "--token",
        "tok_1",
        "mess",
        "--day",
        "monday",
        "--meal",
        "lunch",
        "--refresh",
    ])
    .unwrap();
    assert!(mess.json);
    assert_eq!(mess.token.as_deref(), Some("tok_1"));
    match mess.command {
        Some(Commands::Mess(args)) => {
            assert_eq!(args.day.as_deref(), Some("monday"));
            assert_eq!(args.meal.as_deref(), Some("lunch"));
            assert!(args.refresh);
        }
        other => panic!("Expected Mess, got {:?}", other),
    }

    let att = Cli::try_parse_from([
        "newnewton",
        "attendance",
        "--target",
        "0.80",
        "--course",
        "PSP",
        "--json",
    ])
    .unwrap();
    assert!(att.json);
    match att.command {
        Some(Commands::Attendance(args)) => {
            assert_eq!(args.target, Some(0.80));
            assert_eq!(args.course.as_deref(), Some("PSP"));
        }
        other => panic!("Expected Attendance, got {:?}", other),
    }

    assert!(matches!(
        Cli::try_parse_from(["newnewton", "quizzes", "--refresh"])
            .unwrap()
            .command,
        Some(Commands::Quizzes(_))
    ));
    assert!(matches!(
        Cli::try_parse_from(["newnewton", "assignments", "--refresh"])
            .unwrap()
            .command,
        Some(Commands::Assignments(_))
    ));
    let setup_pos = Cli::try_parse_from(["newnewton", "setup", "tok_setup"]).unwrap();
    assert!(setup_pos.token.is_none());
    match setup_pos.command {
        Some(Commands::Setup(args)) => assert_eq!(args.token.as_deref(), Some("tok_setup")),
        other => panic!("Expected Setup, got {:?}", other),
    }

    let setup_flag_after =
        Cli::try_parse_from(["newnewton", "--json", "setup", "--token", "tok_flag"]).unwrap();
    assert!(setup_flag_after.json);
    assert_eq!(setup_flag_after.token.as_deref(), Some("tok_flag"));
    match setup_flag_after.command {
        Some(Commands::Setup(args)) => assert!(args.token.is_none()),
        other => panic!("Expected Setup, got {:?}", other),
    }

    let setup_both =
        Cli::try_parse_from(["newnewton", "--token", "flag_tok", "setup", "pos_tok"]).unwrap();
    assert_eq!(setup_both.token.as_deref(), Some("flag_tok"));
    match setup_both.command {
        Some(Commands::Setup(args)) => assert_eq!(args.token.as_deref(), Some("pos_tok")),
        other => panic!("Expected Setup, got {:?}", other),
    }

    let setup_empty_bearer = Cli::try_parse_from(["newnewton", "setup", "Bearer   "]).unwrap();
    assert!(setup_empty_bearer.token.is_none());
    match setup_empty_bearer.command {
        Some(Commands::Setup(args)) => assert_eq!(args.token.as_deref(), Some("Bearer   ")),
        other => panic!("Expected Setup, got {:?}", other),
    }

    let setup_empty_str = Cli::try_parse_from(["newnewton", "setup", ""]).unwrap();
    assert!(setup_empty_str.token.is_none());
    match setup_empty_str.command {
        Some(Commands::Setup(args)) => assert_eq!(args.token.as_deref(), Some("")),
        other => panic!("Expected Setup, got {:?}", other),
    }

    let mut cmd = Cli::command();
    cmd.build();
    let setup_cmd = cmd.find_subcommand_mut("setup").unwrap();
    let setup_help = setup_cmd.render_help().to_string();
    assert!(
        setup_help.contains("--token <AUTH_TOKEN>"),
        "Expected --token <AUTH_TOKEN> in setup help, got:\n{}",
        setup_help
    );
    assert!(matches!(
        Cli::try_parse_from(["newnewton", "whoami"])
            .unwrap()
            .command,
        Some(Commands::Whoami)
    ));
    assert!(matches!(
        Cli::try_parse_from(["newnewton", "status"])
            .unwrap()
            .command,
        Some(Commands::Status)
    ));
    assert!(matches!(
        Cli::try_parse_from(["newnewton", "config", "--show"])
            .unwrap()
            .command,
        Some(Commands::Config(_))
    ));
    assert!(matches!(
        Cli::try_parse_from(["newnewton", "cache", "--clear"])
            .unwrap()
            .command,
        Some(Commands::Cache(_))
    ));
}
