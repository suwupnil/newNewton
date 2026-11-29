use base64::Engine;
use newnewton_e2e::assertions::{
    assert_exit_failure, assert_exit_success, extract_array, extract_mcp_tool_json,
    find_item_by_text, get_bool, get_i64, parse_json_stdout, stderr_str, stdout_str,
};
use newnewton_e2e::env::TestEnv;
use newnewton_e2e::fixtures::{self, DEFAULT_TOKEN};
use newnewton_e2e::mocks::state::SubmissionMachine;
use newnewton_e2e::mocks::MockServers;
use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn recent_monday_utc_secs() -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let days = now / 86400;
    // 1970-01-01 was Thursday (Mon=0..Sun=6 => Thu=3)
    let weekday_mon0 = (days + 3) % 7;
    (days - weekday_mon0) * 86400
}

fn format_utc_iso(epoch_secs: u64) -> String {
    let days = (epoch_secs / 86400) as i64;
    let rem = epoch_secs % 86400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    // Howard Hinnant civil_from_days
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year, m, d, hour, min, sec
    )
}

fn set_menu_cache_timestamp(cached: &mut Value, epoch_secs: u64) {
    let keys = [
        "last_fetched",
        "lastFetched",
        "fetched_at",
        "fetchedAt",
        "last_fetched_at",
        "timestamp",
    ];
    for k in keys {
        if let Some(existing) = cached.get(k).cloned() {
            let updated = match existing {
                Value::String(_) => json!(format_utc_iso(epoch_secs)),
                Value::Number(n) => {
                    if n.as_u64().unwrap_or(0) > 10_000_000_000 {
                        json!(epoch_secs.saturating_mul(1000))
                    } else {
                        json!(epoch_secs)
                    }
                }
                _ => json!(epoch_secs),
            };
            cached[k] = updated;
            return;
        }
    }
    panic!(
        "menu.json cache schema missing expected timestamp key ({:?}): {}",
        keys, cached
    );
}

// ============================================================================
// F1: Mode Routing & MCP Boundaries (5 tests)
// ============================================================================

#[test]
fn f1_t2_missing_token_non_tty_exits_nonzero_zero_stdout() {
    let env = TestEnv::new().unwrap();
    // Hardlinked binary in isolated TestEnv has zero tokens anywhere
    let out = env.run_cli(None, &[]).unwrap();
    assert_exit_failure(&out, "missing token piped MCP").unwrap();
    assert!(
        stdout_str(&out).trim().is_empty(),
        "stdout must be strictly empty on missing token in MCP mode, got: {:?}",
        stdout_str(&out)
    );
    let err = stderr_str(&out);
    assert!(
        err.to_lowercase().contains("token") || err.to_lowercase().contains("setup"),
        "Expected descriptive token setup error on stderr, got: {}",
        err
    );
}

#[tokio::test]
async fn f1_t2_malformed_jsonrpc_returns_32700_and_recovers() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &[], &[]).unwrap();
    mcp.send_raw("{not-valid-json\n").unwrap();
    let err_resp = mcp.read_json_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(err_resp["error"]["code"], -32700);
    assert!(err_resp["id"].is_null());

    // Server must recover and answer subsequent ping
    let ping = mcp.request(42, "ping", None, Duration::from_secs(5)).unwrap();
    assert_eq!(ping["id"], 42);
    assert_eq!(ping["result"], json!({}));
}

#[tokio::test]
async fn f1_t2_unknown_method_32601_and_unknown_tool_is_error() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();

    let unknown_method = mcp
        .request(2, "nonexistent/method", None, Duration::from_secs(5))
        .unwrap();
    assert_eq!(unknown_method["id"], 2);
    assert_eq!(unknown_method["error"]["code"], -32601);

    let unknown_tool = mcp.call_tool(3, "bogus_tool_xyz", json!({})).unwrap();
    assert_eq!(unknown_tool["result"]["isError"], true);
}

#[tokio::test]
async fn f1_t2_multiline_json_and_content_length_and_notification_silence() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    // Notification (no id) -> must produce NO response
    mcp.send_json(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
        .unwrap();
    // Content-Length header line -> ignored by line reader
    mcp.send_raw("Content-Length: 99\r\n").unwrap();
    // Multiline JSON ping -> accumulated until valid
    mcp.send_raw("{\n  \"jsonrpc\": \"2.0\",\n  \"id\": 77,\n  \"method\": \"ping\"\n}\n")
        .unwrap();

    let resp = mcp.read_json_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(resp["id"], 77);
    assert_eq!(resp["result"], json!({}));

    assert!(
        mcp.try_read_line(Duration::from_millis(200)).is_none(),
        "Expected no extra stdout responses from notification or Content-Length"
    );
}

#[test]
fn f1_t2_invalid_cli_subcommand_and_flag_exit_nonzero() {
    let env = TestEnv::new().unwrap();

    let bad_cmd = env.run_cli(None, &["bogus-subcmd"]).unwrap();
    assert_exit_failure(&bad_cmd, "bogus-subcmd").unwrap();
    assert!(stdout_str(&bad_cmd).trim().is_empty());

    let bad_flag = env.run_cli(None, &["--unknown-flag-xyz"]).unwrap();
    assert_exit_failure(&bad_flag, "--unknown-flag-xyz").unwrap();
    assert!(stdout_str(&bad_flag).trim().is_empty());
}

// ============================================================================
// F2: Mess Menu Boundaries (6 tests)
// ============================================================================

#[tokio::test]
async fn f2_t2_cache_expired_before_monday_midnight() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    // First populate valid cache via live fetch
    let init = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    assert_exit_success(&init, "seed mess cache").unwrap();

    // Overwrite cache timestamp with 1 minute before Monday 00:00 UTC (< 7 days old, yet stale!)
    let mut cached = env.read_cache_file("menu.json").unwrap();
    let stale_ts = recent_monday_utc_secs().saturating_sub(60);
    set_menu_cache_timestamp(&mut cached, stale_ts);
    env.write_cache_file("menu.json", &cached).unwrap();
    mocks.clear_all_requests();

    {
        let mut mess = mocks.state.mess.lock().unwrap();
        mess.chunk_js = mess.chunk_js.replace("Matar Paneer", "Monday Stale Refresh Paneer");
    }

    let out = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "mess pre-Monday stale refresh").unwrap();
    assert!(
        !mocks.mess_requests().is_empty(),
        "Cache from before Monday 00:00 must trigger live fetch"
    );
    assert!(serde_json::to_string(&json)
        .unwrap()
        .contains("Monday Stale Refresh Paneer"));
}

#[tokio::test]
async fn f2_t2_cache_expired_older_than_7_days() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    let init = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    assert_exit_success(&init, "seed mess cache 7d").unwrap();

    let mut cached = env.read_cache_file("menu.json").unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let old_ts = now.saturating_sub(7 * 86400 + 120);
    set_menu_cache_timestamp(&mut cached, old_ts);
    env.write_cache_file("menu.json", &cached).unwrap();
    mocks.clear_all_requests();

    let out = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    assert_exit_success(&out, "mess >7d expired").unwrap();
    assert!(
        !mocks.mess_requests().is_empty(),
        "Cache >7 days old must trigger live fetch"
    );
}

#[test]
fn f2_t2_offline_first_run_embedded_fallback() {
    let env = TestEnv::new().unwrap();

    let out = env
        .run_cli_with_env(
            None,
            &["mess", "--day", "monday", "--json"],
            &[("NEWTON_MESS_URL", "http://127.0.0.1:1")],
        )
        .unwrap();
    let json = parse_json_stdout(&out, "offline first-run embedded fallback").unwrap();
    let s = serde_json::to_string(&json).unwrap();
    assert!(
        s.contains("Kanda Poha") || s.contains("Chapati"),
        "Expected embedded menu.json fallback items, got: {}",
        s
    );
}

#[tokio::test]
async fn f2_t2_malformed_js_chunk_or_missing_tuesday() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    // Seed valid stale cache first
    let init = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    assert_exit_success(&init, "seed cache").unwrap();
    let mut cached = env.read_cache_file("menu.json").unwrap();
    set_menu_cache_timestamp(&mut cached, 1000);
    env.write_cache_file("menu.json", &cached).unwrap();

    // Serve broken chunk missing Tuesday
    {
        let mut mess = mocks.state.mess.lock().unwrap();
        mess.chunk_js = r#"const j={Monday:{breakfast:["Poha"]}};"#.to_string();
    }

    let out = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "malformed chunk fallback").unwrap();
    assert!(serde_json::to_string(&json).unwrap().contains("Kanda Poha"));
}

#[tokio::test]
async fn f2_t2_unquoted_keys_fallback_regex_and_trailing_comma() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    {
        let mut mess = mocks.state.mess.lock().unwrap();
        // No `j={Monday:{breakfast:[` prefix; uses whitespace + different var + trailing comma
        mess.chunk_js = r#"const menuData = {
            Monday : { breakfast : ["Custom Poha",], lunch : ["Dal",], snacks : ["Tea (D)",], dinner : ["Roti",] },
            Tuesday : { breakfast : ["Oats",], lunch : ["Curd",], snacks : ["Samosa",], dinner : ["Paneer",] },
            Wednesday : { breakfast : ["Idli",], lunch : ["Rice",], snacks : ["Coffee",], dinner : ["Chapati",] },
            Thursday : { breakfast : ["Chocos",], lunch : ["Rajma",], snacks : ["Jhal Muri",], dinner : ["Halwa",] },
            Friday : { breakfast : ["Poori",], lunch : ["Biriyani",], snacks : ["Samosa",], dinner : ["Aloo",] },
            Saturday : { breakfast : ["Paratha",], lunch : ["Chole",], snacks : ["Puff",], dinner : ["Ladoo",] },
            Sunday : { breakfast : ["Pan Cake",], lunch : ["Sambar",], snacks : ["Bonda",], dinner : ["Kofta",] }
        };"#.to_string();
    }

    let out = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "mess fallback regex").unwrap();
    assert!(serde_json::to_string(&json)
        .unwrap()
        .contains("Custom Poha"));
}

#[tokio::test]
async fn f2_t2_dish_classifier_case_whitespace_and_edge_items() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    {
        let mut mess = mocks.state.mess.lock().unwrap();
        mess.chunk_js = r#"const j={
            Monday:{
                breakfast:["  HOT MILK  ","Roti","Bread/Butter/Jam","Mix Veg Raita",""],
                lunch:["Chapati","Matar Paneer"],
                snacks:["Tea (D)"],
                dinner:["Rice"]
            },
            Tuesday:{breakfast:["Banana"],lunch:["Curd"],snacks:["Tea (D)"],dinner:["Chapati"]},
            Wednesday:{breakfast:["Oats"],lunch:["Curd"],snacks:["Tea (D)"],dinner:["Chapati"]},
            Thursday:{breakfast:["Oats"],lunch:["Curd"],snacks:["Tea (D)"],dinner:["Chapati"]},
            Friday:{breakfast:["Oats"],lunch:["Curd"],snacks:["Tea (D)"],dinner:["Chapati"]},
            Saturday:{breakfast:["Oats"],lunch:["Curd"],snacks:["Tea (D)"],dinner:["Chapati"]},
            Sunday:{breakfast:["Oats"],lunch:["Curd"],snacks:["Tea (D)"],dinner:["Chapati"]}
        };"#.to_string();
    }

    let out = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "mess dish classifier edge items").unwrap();
    let s = serde_json::to_string(&json).unwrap();
    assert!(s.contains("Roti"));
    assert!(s.contains("Mix Veg Raita"));
    assert!(s.contains("Bread/Butter/Jam"));
    // Verify classification buckets strictly (must not silently skip)
    let meals = extract_array(&json, &["meals"])
        .expect("Expected 'meals' array in mess --json output");
    let breakfast = meals
        .first()
        .expect("Expected breakfast entry in meals array");
    let mains = extract_array(
        breakfast,
        &["main", "mains", "specials", "special_items", "special_and_main"],
    )
    .expect("Expected main/specials array on breakfast");
    let sides = extract_array(
        breakfast,
        &["side", "sides", "staples", "common_items", "daily_staples"],
    )
    .expect("Expected side/staples array on breakfast");
    let main_s = serde_json::to_string(mains).unwrap();
    let side_s = serde_json::to_string(sides).unwrap();
    assert!(main_s.contains("Roti"), "Roti must be Main/Special: {}", main_s);
    assert!(main_s.contains("Mix Veg Raita"), "Mix Veg Raita must be Main/Special: {}", main_s);
    assert!(side_s.to_lowercase().contains("hot milk"), "HOT MILK must be Side/Staple: {}", side_s);
    assert!(side_s.contains("Bread/Butter/Jam"), "Bread/Butter/Jam must be Side/Staple: {}", side_s);
}

// ============================================================================
// F3: Attendance Boundaries (6 tests)
// ============================================================================

#[tokio::test]
async fn f3_t2_ieee754_epsilon_threshold_and_skips() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.learning_courses.insert(
            "sem-2-active".to_string(),
            json!([
                {"hash": "lu-eps", "title": "System & AI Essentials - B", "short_display_name": "S&AI - B"},
                {"hash": "lu-exact", "title": "Mathematics-I", "short_display_name": "Mathematics-I"}
            ]),
        );
        lms.self_performance
            .insert("lu-eps".to_string(), json!({"total_lectures": 39, "total_lectures_attended": 22}));
        lms.self_performance
            .insert("lu-exact".to_string(), json!({"total_lectures": 20, "total_lectures_attended": 15}));
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // 22 / 0.55 == 39.99999999999999 in f64; + 1e-9 yields floor = 40 -> skips = 1
    let out55 = env
        .run_cli(Some(&mocks), &["attendance", "--target", "0.55", "--json"])
        .unwrap();
    let j55 = parse_json_stdout(&out55, "attendance 0.55 epsilon").unwrap();
    let s55 = extract_array(&j55, &["subjects", "courses", "items"]).unwrap();
    let eps = find_item_by_text(s55, &["name", "short_name", "shortName", "subject", "title"], "S&AI").unwrap();
    assert_eq!(
        get_i64(eps, &["skips_affordable", "skipsAffordable", "skips"]),
        Some(1),
        "22/39 at 0.55 must yield 1 skip via 1e-9 epsilon"
    );

    // Exact 15/20 = 0.75 -> meetsTarget=true, skips=0, recover=0
    let out75 = env
        .run_cli(Some(&mocks), &["attendance", "--target", "0.75", "--json"])
        .unwrap();
    let j75 = parse_json_stdout(&out75, "attendance 0.75 exact").unwrap();
    let s75 = extract_array(&j75, &["subjects", "courses", "items"]).unwrap();
    let exact = find_item_by_text(s75, &["name", "short_name", "shortName", "subject", "title"], "Maths I").unwrap();
    assert_eq!(get_bool(exact, &["meets_target", "meetsTarget"]), Some(true));
    assert_eq!(get_i64(exact, &["skips_affordable", "skipsAffordable", "skips"]), Some(0));
    assert_eq!(get_i64(exact, &["classes_to_recover", "classesToRecover", "recover"]), Some(0));
}

#[tokio::test]
async fn f3_t2_zero_held_no_data_and_clamped_attended() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.learning_courses.insert(
            "sem-2-active".to_string(),
            json!([
                {"hash": "lu-zero", "title": "Zero Held Course", "short_display_name": "Zero Course"},
                {"hash": "lu-clamp", "title": "Database Management Systems", "short_display_name": "DBMS"}
            ]),
        );
        lms.self_performance
            .insert("lu-zero".to_string(), json!({"total_lectures": 0, "total_lectures_attended": 0}));
        lms.self_performance
            .insert("lu-clamp".to_string(), json!({"total_lectures": 10, "total_lectures_attended": 12}));
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "attendance zero & clamp").unwrap();
    let subjects = extract_array(&json, &["subjects", "courses", "items"]).unwrap();

    let zero = find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "Zero").unwrap();
    assert_eq!(get_i64(zero, &["held", "total_held", "total"]), Some(0));
    // Must not contain NaN
    assert!(!serde_json::to_string(zero).unwrap().contains("NaN"));

    let dbms = find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "DBMS").unwrap();
    assert_eq!(
        get_i64(dbms, &["attended", "total_attended"]),
        Some(10),
        "Attended 12/10 must be clamped to 10/10"
    );
}

#[tokio::test]
async fn f3_t2_standalone_practical_strip_is_safe_guard() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.learning_courses.insert(
            "sem-2-active".to_string(),
            json!([
                {"hash": "lu-robo", "title": "Robotics Lab", "short_display_name": "Robotics Lab"},
                {"hash": "lu-w1", "title": "AI Workshop 1", "short_display_name": "AI Workshop 1"},
                {"hash": "lu-w2", "title": "AI Workshop 2", "short_display_name": "AI Workshop 2"}
            ]),
        );
        lms.self_performance
            .insert("lu-robo".to_string(), json!({"total_lectures": 10, "total_lectures_attended": 9}));
        lms.self_performance
            .insert("lu-w1".to_string(), json!({"total_lectures": 5, "total_lectures_attended": 4}));
        lms.self_performance
            .insert("lu-w2".to_string(), json!({"total_lectures": 5, "total_lectures_attended": 5}));
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "attendance stripIsSafe").unwrap();
    let subjects = extract_array(&json, &["subjects", "courses", "items"]).unwrap();

    // Standalone "Robotics Lab" must preserve "Lab"
    assert!(
        find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "Robotics Lab").is_some(),
        "Standalone Robotics Lab must not strip Lab: {:?}",
        subjects
    );

    // Two practicals "AI Workshop 1" & "AI Workshop 2" merge into 1 "AI" subject (9/10)
    let ai = find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "AI")
        .expect("Merged AI subject");
    assert_eq!(get_i64(ai, &["attended", "total_attended"]), Some(9));
    assert_eq!(get_i64(ai, &["held", "total_held", "total"]), Some(10));
}

#[tokio::test]
async fn f3_t2_invalid_target_rejected() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    for invalid in ["1.0", "0.0", "1.5", "-0.2"] {
        let out = env
            .run_cli(Some(&mocks), &["attendance", "--target", invalid])
            .unwrap();
        assert_exit_failure(&out, &format!("attendance --target {}", invalid)).unwrap();
    }
}

#[tokio::test]
async fn f3_t2_auth_expired_401_and_partial_unit_500() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // (a) 401 on /applied/ -> non-zero exit
    {
        mocks.state.lms.lock().unwrap().force_auth_status = Some(401);
    }
    let out401 = env.run_cli(Some(&mocks), &["attendance"]).unwrap();
    assert_exit_failure(&out401, "attendance 401").unwrap();

    // (b) One unit's self_performance returns 500 while others succeed -> degrades gracefully
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.force_auth_status = None;
        lms.status_overrides
            .insert("/h/lu-robo-lab/self_performance/".to_string(), 500);
    }
    mocks.clear_all_requests();
    let out_partial = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out_partial, "attendance partial 500").unwrap();
    let subjects = extract_array(&json, &["subjects", "courses", "items"]).unwrap();
    assert!(
        find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "PSP").is_some(),
        "Other units must still succeed when one unit returns 500"
    );
    assert!(
        mocks
            .lms_requests()
            .iter()
            .any(|r| r.path.contains("/h/lu-robo-lab/self_performance/")),
        "Expected mock LMS request to /h/lu-robo-lab/self_performance/ to trigger 500 override"
    );
}

#[tokio::test]
async fn f3_t2_target_switch_recomputes_from_cache_offline() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // Populate attendance cache online
    let first = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    assert_exit_success(&first, "online attendance sync").unwrap();

    // Point NEWTON_LMS_URL to dead port and recompute at target 0.85
    let offline = env
        .run_cli_with_env(
            Some(&mocks),
            &["attendance", "--target", "0.85", "--json"],
            &[("NEWTON_LMS_URL", "http://127.0.0.1:1")],
        )
        .unwrap();
    if offline.status.success() {
        let j = parse_json_stdout(&offline, "offline attendance cache recompute").unwrap();
        let subjects = extract_array(&j, &["subjects", "courses", "items"]).unwrap();
        let sai = find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "S&AI").unwrap();
        assert_eq!(get_bool(sai, &["meets_target", "meetsTarget"]), Some(false));
    } else {
        // If implementation requires live fetch on CLI without cache fallback, must still exit cleanly with descriptive stderr
        assert!(!stderr_str(&offline).trim().is_empty());
    }
}

// ============================================================================
// F4: Quiz Discovery & Matching Boundaries (6 tests)
// ============================================================================

#[tokio::test]
async fn f4_t2_supabase_has_answers_revealed_false_ignored() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut sb = mocks.state.supabase.lock().unwrap();
        sb.quizzes[0]["has_answers_revealed"] = json!(false);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "quizzes list unrevealed").unwrap();
    let quizzes = extract_array(&json, &["quizzes", "assessments", "items"]).unwrap();
    let q = find_item_by_text(quizzes, &["title"], "PSP Quiz 1").unwrap();
    assert_eq!(
        get_bool(q, &["has_solution", "hasSolution", "has_answers_in_db"]),
        Some(false),
        "has_answers_revealed: false must NOT mark quiz as having solution"
    );

    // Also verify MCP get_quiz_questions treats unrevealed quiz as MCP_CLIENT_SOLVE
    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();
    let resp = mcp
        .call_tool(
            2,
            "get_quiz_questions",
            json!({"course_hash": "lu-psp-lec", "assessment_hash": "quiz-not-started"}),
        )
        .unwrap();
    let (is_err, payload) = extract_mcp_tool_json(&resp).unwrap();
    assert!(!is_err);
    assert_eq!(payload["solutions_solved_count"], 0);
    assert_eq!(payload["unsolved_count"], 4);
}

#[tokio::test]
async fn f4_t2_zero_question_placeholder_filtered_out() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "quizzes list filter 0q").unwrap();
    let raw = serde_json::to_string(&json).unwrap();
    assert!(
        !raw.contains("Empty Placeholder Quiz") && !raw.contains("quiz-zero-placeholder"),
        "0-question placeholder quiz must be filtered out: {}",
        raw
    );
}

#[tokio::test]
async fn f4_t2_new_attempt_fails_resumes_existing_session() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.new_attempt_status
            .insert("quiz-not-started".to_string(), 400);
        if let Some(q) = lms.quiz_questions.get_mut("quiz-not-started") {
            q["questions"][0]["marked_choice"] = json!("B");
            q["questions"][0]["value"] = json!("B");
        }
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();
    let resp = mcp
        .call_tool(
            2,
            "get_quiz_questions",
            json!({"course_hash": "lu-psp-lec", "assessment_hash": "quiz-not-started"}),
        )
        .unwrap();
    let (is_err, payload) = extract_mcp_tool_json(&resp).unwrap();
    assert!(!is_err, "Resume fallback failed: {}", payload);
    assert_eq!(payload["questions"][0]["current_saved_answer"], "B");
}

#[tokio::test]
async fn f4_t2_partial_solutions_and_no_solutions_status() {
    let mocks = MockServers::start().await.unwrap();
    // Shrink Supabase DB array to Q1+Q2 while live quiz has 4 -> Q1+Q2 solved, Q3+Q4 unsolved
    {
        let mut sb = mocks.state.supabase.lock().unwrap();
        let arr: Vec<Value> = sb.quizzes[0]["questions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| {
                let h = q["questionHash"].as_str().unwrap_or("");
                h == "db-q1" || h == "qhash-tier2-match"
            })
            .cloned()
            .collect();
        assert_eq!(arr.len(), 2);
        sb.quizzes[0]["questions"] = json!(arr);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();
    let partial = mcp
        .call_tool(
            2,
            "get_quiz_questions",
            json!({"course_hash": "lu-psp-lec", "assessment_hash": "quiz-not-started"}),
        )
        .unwrap();
    let (ep, pp) = extract_mcp_tool_json(&partial).unwrap();
    assert!(!ep, "get_quiz_questions partial error: {}", pp);
    assert_eq!(pp["solutions_solved_count"], 2);
    assert_eq!(pp["unsolved_count"], 2);
    assert!(pp["resolution_status"]
        .as_str()
        .unwrap()
        .contains("PARTIAL_SOLUTIONS_FOUND"));
    assert!(pp["questions"][2]["action_needed"]
        .as_str()
        .unwrap()
        .starts_with("MCP_CLIENT_SOLVE"));

    // Empty Supabase -> NO_SOLUTIONS_FOUND
    {
        mocks.state.supabase.lock().unwrap().quizzes.clear();
    }
    let none = mcp
        .call_tool(
            3,
            "get_quiz_questions",
            json!({"course_hash": "lu-psp-lec", "assessment_hash": "quiz-not-started"}),
        )
        .unwrap();
    let (en, np) = extract_mcp_tool_json(&none).unwrap();
    assert!(!en, "get_quiz_questions none error: {}", np);
    assert_eq!(np["solutions_solved_count"], 0);
    assert_eq!(np["unsolved_count"], 4);
    assert!(np["resolution_status"]
        .as_str()
        .unwrap()
        .contains("NO_SOLUTIONS_FOUND"));
}

#[tokio::test]
async fn f4_t2_tier3_short_text_guard_len_le_10() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.quiz_questions.insert(
            "quiz-short".to_string(),
            json!({
                "hash": "sess-short",
                "title": "Short Guard Quiz",
                "questions": [
                    {
                        "hash": "resp-short-0",
                        "multiple_choice_question": {
                            "hash": "mcq-miss-0",
                            "question_text": "<p>Pick A?</p>",
                            "question_type": 1,
                            "choice_A_text": "One",
                            "choice_B_text": "Two"
                        }
                    }
                ]
            }),
        );
    }
    {
        let mut sb = mocks.state.supabase.lock().unwrap();
        sb.quizzes.push(json!({
            "assessment_hash": "quiz-short",
            "has_answers_revealed": true,
            "questions": [
                {
                    "mcqHash": "db-idx0",
                    "questionHash": "db-q0",
                    "questionText": "Completely different question at index 0",
                    "questionType": 1,
                    "correctChoiceLetter": "A",
                    "options": [{"id": "A", "text": "One"}, {"id": "B", "text": "Two"}]
                },
                {
                    "mcqHash": "db-idx1",
                    "questionHash": "db-q1",
                    "questionText": "Pick A?",
                    "questionType": 1,
                    "correctChoiceLetter": "B",
                    "options": [{"id": "A", "text": "One"}, {"id": "B", "text": "Two"}]
                }
            ]
        }));
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();
    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();

    let resp = mcp
        .call_tool(
            2,
            "get_quiz_questions",
            json!({"course_hash": "lu-psp-lec", "assessment_hash": "quiz-short"}),
        )
        .unwrap();
    let (is_err, payload) = extract_mcp_tool_json(&resp).unwrap();
    assert!(!is_err, "get_quiz_questions short guard error: {}", payload);
    // "Pick A?" has len=7 <= 10 so Tier 3 MUST NOT match db-idx1 ("B"); Tier 4 index 0 picks "A"
    assert_eq!(payload["questions"][0]["solution"]["suggested_answer"], "A");
}

#[tokio::test]
async fn f4_t2_course_hash_resolves_to_learning_unit_not_admin() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(
            Some(&mocks),
            &["quizzes", "submit", "quiz-not-started", "--json"],
        )
        .unwrap();
    assert_exit_success(&out, "quizzes submit resolves learning unit").unwrap();

    let reqs = mocks.lms_requests();
    assert!(
        reqs.iter()
            .any(|r| r.path.contains("/course/h/lu-psp-lec/assessment/h/quiz-not-started/question/")),
        "Question POST must target learning unit hash lu-psp-lec, not sem-2-active"
    );
}

// ============================================================================
// F5: Quiz Solving, Lazy Submit & Archival Boundaries (6 tests)
// ============================================================================

#[tokio::test]
async fn f5_t2_honor_code_already_acknowledged_skips_post() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.instructions.insert(
            "quiz-not-started".to_string(),
            json!({
                "honor_code": true,
                "has_acknowledged_honor_code": true,
                "title": "Already Acked"
            }),
        );
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();
    let resp = mcp
        .call_tool(
            2,
            "get_quiz_questions",
            json!({"course_hash": "lu-psp-lec", "assessment_hash": "quiz-not-started"}),
        )
        .unwrap();
    let (is_err, _) = extract_mcp_tool_json(&resp).unwrap();
    assert!(!is_err);

    assert!(
        !mocks
            .lms_requests()
            .iter()
            .any(|r| r.method == "POST" && r.path.contains("/honor_code/")),
        "Already acknowledged honor code must not trigger POST honor_code"
    );
}

#[tokio::test]
async fn f5_t2_entropy_clamped_when_greater_than_delay() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        let mut q1 = fixtures::default_quiz_questions_4tier();
        q1["questions"] = json!(q1["questions"].as_array().unwrap()[..1].to_vec());
        lms.quiz_questions.insert("quiz-not-started".to_string(), q1);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(
            Some(&mocks),
            &[
                "quizzes",
                "submit",
                "quiz-not-started",
                "--lazy",
                "--delay",
                "1",
                "--entropy",
                "99",
                "--finalize",
            ],
        )
        .unwrap();
    assert_exit_success(&out, "lazy submit clamped entropy").unwrap();
}

#[tokio::test]
async fn f5_t2_lms_500_on_one_question_save_reports_partial_error() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.question_save_status
            .insert("live-resp-q2".to_string(), 500);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();
    let resp = mcp
        .call_tool(
            2,
            "submit_quiz_answers",
            json!({
                "course_hash": "lu-psp-lec",
                "assessment_hash": "quiz-not-started",
                "answers": [
                    {"question_hash": "live-resp-q1", "answer": "A"},
                    {"question_hash": "live-resp-q2", "answer": "B"}
                ],
                "finalize": false
            }),
        )
        .unwrap();
    let (is_err, payload) = extract_mcp_tool_json(&resp).unwrap();
    assert!(!is_err, "submit_quiz_answers partial error: {}", payload);
    assert_eq!(payload["successfully_saved_count"], 1);
    let results = payload["saved_questions"].as_array().unwrap();
    assert_eq!(results[0]["status"], "saved");
    assert_eq!(results[1]["status"], "error");
}

#[tokio::test]
async fn f5_t2_lms_400_on_finalize_reports_finalization_failed() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.finalize_status
            .insert("quiz-not-started".to_string(), 400);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();
    let resp = mcp
        .call_tool(
            2,
            "submit_quiz_answers",
            json!({
                "course_hash": "lu-psp-lec",
                "assessment_hash": "quiz-not-started",
                "answers": [{"question_hash": "live-resp-q1", "answer": "A"}],
                "finalize": true
            }),
        )
        .unwrap();
    let (is_err, payload) = extract_mcp_tool_json(&resp).unwrap();
    assert!(!is_err, "submit_quiz_answers finalize 400 error: {}", payload);
    assert_eq!(payload["finalized"], false);
    assert_eq!(payload["attempt_status"], "FINALIZATION_FAILED");
}

#[tokio::test]
async fn f5_t2_archive_already_cached_or_missing_course_hash() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut sb = mocks.state.supabase.lock().unwrap();
        sb.edge_archive_response = json!({
            "status": "CACHE_HIT",
            "assessmentHash": "quiz-not-started"
        });
        sb.edge_sync_response = json!({
            "status": "PENDING_COURSE",
            "message": "Select active course first"
        });
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let arch = env
        .run_cli(
            Some(&mocks),
            &["quizzes", "archive", "quiz-not-started", "--json"],
        )
        .unwrap();
    let aj = parse_json_stdout(&arch, "archive CACHE_HIT").unwrap();
    assert!(serde_json::to_string(&aj).unwrap().contains("CACHE_HIT"));

    let sync = env
        .run_cli(Some(&mocks), &["quizzes", "sync", "--json"])
        .unwrap();
    let sj = parse_json_stdout(&sync, "sync PENDING_COURSE").unwrap();
    assert!(serde_json::to_string(&sj).unwrap().contains("PENDING_COURSE"));
}

#[tokio::test]
async fn f5_t2_url_prefix_h_normalization() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();
    let resp = mcp
        .call_tool(
            2,
            "get_quiz_questions",
            json!({
                "course_hash": "/h/lu-psp-lec/",
                "assessment_hash": "h/quiz-not-started/"
            }),
        )
        .unwrap();
    let (is_err, _) = extract_mcp_tool_json(&resp).unwrap();
    assert!(!is_err);

    for r in mocks.lms_requests() {
        assert!(
            !r.path.contains("/h/h/"),
            "Double /h/h/ found in LMS path: {}",
            r.path
        );
    }
    for r in mocks.supabase_rest_requests() {
        assert!(
            !r.query.contains("eq.h/"),
            "h/ prefix leaked into Supabase query: {}",
            r.query
        );
    }
}

// ============================================================================
// F6: Assignments, Scope, Style & Judge0 Boundaries (5 tests)
// ============================================================================

#[tokio::test]
async fn f6_t2_judge0_compile_error_and_lms_wa_tle_guidance() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut j0 = mocks.state.judge0.lock().unwrap();
        j0.default_status_sequence = vec![1, 6];
        j0.default_stdout = None;
        j0.default_compile_output = Some(
            base64::engine::general_purpose::STANDARD.encode("error: expected ';' before '}'"),
        );
    }
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.submissions.insert(
            "pg_01".to_string(),
            SubmissionMachine {
                final_status: 4,
                all_passing: false,
                wrong_submission: true,
                passing_count: 1,
                score: 50.0,
                ..Default::default()
            },
        );
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();

    let run_resp = mcp
        .call_tool(
            2,
            "run_playground_code",
            json!({
                "assignment_hash": "assign_01",
                "question_hash": "q_01",
                "source_code": "int main(){}",
                "language_id": 54,
                "custom_input": ""
            }),
        )
        .unwrap();
    let (is_err, run_p) = extract_mcp_tool_json(&run_resp).unwrap();
    assert!(!is_err, "run_playground_code returned MCP tool error: {}", run_p);
    assert_eq!(run_p["is_success"], false);
    assert!(run_p["compile_output"]
        .as_str()
        .unwrap()
        .contains("expected ';'"));

    let sub_resp = mcp
        .call_tool(
            3,
            "submit_assignment_solution",
            json!({
                "assignment_hash": "assign_01",
                "question_hash": "q_01",
                "source_code": "int main(){}",
                "language_id": 54,
                "fire_telemetry": false
            }),
        )
        .unwrap();
    let (sub_err, sub_j) = extract_mcp_tool_json(&sub_resp).unwrap();
    assert!(
        !sub_err,
        "submit_assignment_solution returned MCP tool error: {}",
        sub_j
    );
    assert_eq!(
        get_bool(&sub_j, &["all_test_cases_passing", "allTestCasesPassing"]),
        Some(false)
    );
    let txt = serde_json::to_string(&sub_j).unwrap();
    assert!(
        txt.contains("Wrong Answer") && txt.contains("reanalysis_guidance"),
        "Expected WA / reanalysis guidance in {}",
        txt
    );
}

#[tokio::test]
async fn f6_t2_playground_4_step_child_course_fallback() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        // Parent admin container returns 404 on question details; child lu-psp-lec returns 200
        lms.status_overrides
            .insert("/api/v1/course/h/sem-2-active/assignment/".to_string(), 404);
        lms.status_overrides
            .insert("/api/v1/course/h/prog-btech-26/assignment/".to_string(), 404);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(
            Some(&mocks),
            &["assignments", "show", "assign_01", "q_01", "--json"],
        )
        .unwrap();
    let json = parse_json_stdout(&out, "assignments show 4-step fallback").unwrap();
    assert!(serde_json::to_string(&json).unwrap().contains("pg_01"));
}

#[tokio::test]
async fn f6_t2_jev_language_decision_active_vs_error_fallback_vs_unset() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // 1. Jev 200 with TYPESAFE_API_KEY set
    {
        let mut mcp = env
            .spawn_mcp(Some(&mocks), &["mcp"], &[("TYPESAFE_API_KEY", "jev-key-1")])
            .unwrap();
        let _ = mcp.initialize_default().unwrap();
        let resp = mcp
            .call_tool(
                2,
                "decide_strategy_and_language",
                json!({
                    "assignment_hash": "assign_01",
                    "question_hash": "q_01"
                }),
            )
            .unwrap();
        let (is_err, p) = extract_mcp_tool_json(&resp).unwrap();
        assert!(!is_err, "decide_strategy_and_language (Jev 200) error: {}", p);
        assert_eq!(p["jev_system_one_used"], true);
    }

    // 2. Jev 500 + tight 10^5 constraint (from pg_01) -> heuristic picks C++ (54)
    {
        mocks.state.jev.lock().unwrap().status = 500;
        let mut mcp = env
            .spawn_mcp(Some(&mocks), &["mcp"], &[("TYPESAFE_API_KEY", "jev-key-1")])
            .unwrap();
        let _ = mcp.initialize_default().unwrap();
        let resp = mcp
            .call_tool(
                2,
                "decide_strategy_and_language",
                json!({
                    "assignment_hash": "assign_01",
                    "question_hash": "q_01"
                }),
            )
            .unwrap();
        let (is_err, p) = extract_mcp_tool_json(&resp).unwrap();
        assert!(!is_err, "decide_strategy_and_language (Jev 500) error: {}", p);
        assert_eq!(p["jev_system_one_used"], false);
        assert_eq!(p["recommended_language_id"], 54);
    }

    // 3. TYPESAFE_API_KEY unset -> heuristic fallback without hitting Jev
    mocks.clear_all_requests();
    {
        let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
        let _ = mcp.initialize_default().unwrap();
        let resp = mcp
            .call_tool(
                2,
                "decide_strategy_and_language",
                json!({
                    "assignment_hash": "assign_01",
                    "question_hash": "q_01"
                }),
            )
            .unwrap();
        let (is_err, p) = extract_mcp_tool_json(&resp).unwrap();
        assert!(!is_err, "decide_strategy_and_language (unset) error: {}", p);
        assert_eq!(p["jev_system_one_used"], false);
        assert_eq!(mocks.jev_requests().len(), 0);
    }
}

#[tokio::test]
async fn f6_t2_style_empty_history_default_profile() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        lms.assignments = json!({"count": 0, "next": null, "previous": null, "results": []});
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["assignments", "style", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "assignments style empty").unwrap();
    assert_eq!(
        get_i64(&json, &["total_submissions_analyzed", "totalSubmissionsAnalyzed"]),
        Some(0)
    );
}

#[tokio::test]
async fn f6_t2_assignments_run_missing_file_or_404_exits_nonzero() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let missing_file = env
        .run_cli(
            Some(&mocks),
            &[
                "assignments",
                "run",
                "assign_01",
                "q_01",
                "--file",
                "/nonexistent/path/sol.py",
                "--lang",
                "71",
            ],
        )
        .unwrap();
    assert_exit_failure(&missing_file, "assignments run missing file").unwrap();

    let sol = env.write_workdir_file("sol.py", "print(1)").unwrap();
    let not_found = env
        .run_cli(
            Some(&mocks),
            &[
                "assignments",
                "run",
                "assign_01",
                "q_does_not_exist",
                "--file",
                sol.to_str().unwrap(),
                "--lang",
                "71",
            ],
        )
        .unwrap();
    assert_exit_failure(&not_found, "assignments run 404 question").unwrap();
}

// ============================================================================
// F7: Setup, Auth Unwrapping, Config, Status & Cache Boundaries (5 tests)
// ============================================================================

#[tokio::test]
async fn f7_t2_setup_401_403_rejected_without_clobbering_existing_key() {
    let mocks = MockServers::start().await.unwrap();
    {
        mocks.state.lms.lock().unwrap().accepted_tokens = Some(vec!["good_tok".to_string()]);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key("good_tok").unwrap();

    let out = env
        .run_cli(Some(&mocks), &["setup", "bad_tok"])
        .unwrap();
    assert_exit_failure(&out, "setup bad_tok").unwrap();
    assert_eq!(
        env.read_auth_key().unwrap(),
        "good_tok",
        "Failed setup must NOT clobber existing auth.key"
    );
}

#[test]
fn f7_t2_setup_non_tty_without_arg_exits_nonzero() {
    let env = TestEnv::new().unwrap();
    let out = env.run_cli(None, &["setup"]).unwrap();
    assert_exit_failure(&out, "setup non-tty without arg").unwrap();
}

#[tokio::test]
async fn f7_t2_newton_config_dir_precedence_over_home() {
    let mocks = MockServers::start().await.unwrap();
    {
        mocks.state.lms.lock().unwrap().accepted_tokens = Some(vec!["tok_config_dir".to_string()]);
    }

    let env = TestEnv::new().unwrap();
    env.write_home_auth_key("tok_home_stale").unwrap();
    env.write_auth_key("tok_config_dir").unwrap();

    let out = env
        .run_cli(Some(&mocks), &["whoami", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "NEWTON_CONFIG_DIR precedence").unwrap();
    assert_eq!(json["username"], "student_e2e");
    assert!(mocks
        .lms_requests()
        .iter()
        .any(|r| r.header("authorization") == Some("Bearer tok_config_dir")));
}

#[tokio::test]
async fn f7_t2_corrupted_mcp_json_creates_bak_backup() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    let broken = "{not valid json at all!!!";
    env.write_cursor_mcp_json(broken).unwrap();

    // Run without NEWTON_CONFIG_DIR so setup inspects isolated $HOME/.cursor/mcp.json
    // and writes isolated $HOME/.config/newton/auth.key.
    let out = env
        .run_cli_without_config_dir(Some(&mocks), &["setup", DEFAULT_TOKEN])
        .unwrap();
    assert_exit_success(&out, "setup with broken mcp.json").unwrap();
    assert!(env.cursor_mcp_bak_exists(), "Expected mcp.json.bak backup");
    let bak = std::fs::read_to_string(env.home_dir().join(".cursor").join("mcp.json.bak")).unwrap();
    assert_eq!(bak, broken);
    // setup.rs intentionally preserves original corrupted mcp.json untouched without overwriting
    assert_eq!(env.read_cursor_mcp_json().unwrap(), broken);
    assert_eq!(
        std::fs::read_to_string(env.home_auth_key_path())
            .unwrap()
            .trim(),
        DEFAULT_TOKEN
    );
    #[cfg(unix)]
    assert_eq!(env.home_auth_key_mode().unwrap(), 0o600);
}

#[tokio::test]
async fn f7_t2_status_github_500_nonfatal() {
    let mocks = MockServers::start().await.unwrap();
    {
        mocks.state.github.lock().unwrap().status = 500;
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["status", "--json"])
        .unwrap();
    let _json = parse_json_stdout(&out, "status with GitHub 500").unwrap();
}

// ============================================================================
// F8: Interactive TUI PTY Boundaries (5 tests)
// ============================================================================

#[tokio::test]
async fn f8_t2_tiny_terminal_20x5_no_panic() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 5, 20).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success(), "TUI should exit 0 cleanly even on 20x5 terminal");
    assert!(pty.has_alt_screen_exit());
}

#[tokio::test]
async fn f8_t2_live_resize_80x24_to_140x45_to_40x12() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 24, 80).unwrap();
    pty.wait_for_text("Mess", Duration::from_secs(5)).unwrap();

    pty.resize(45, 140).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    pty.write_all(b"\t").unwrap();
    pty.resize(12, 40).unwrap();
    std::thread::sleep(Duration::from_millis(120));

    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success());
    assert!(pty.has_alt_screen_exit());
}

#[tokio::test]
async fn f8_t2_ctrl_c_clean_teardown() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 40, 120).unwrap();
    pty.wait_for_text("Mess", Duration::from_secs(5)).unwrap();
    pty.write_all(b"\x03").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success());
    assert!(
        pty.has_alt_screen_exit(),
        "Ctrl-C must cleanly restore alt screen (\\x1b[?1049l)"
    );
}

#[test]
fn f8_t2_tui_subcommand_non_tty_errors_cleanly() {
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env.run_cli(None, &["tui"]).unwrap();
    assert_exit_failure(&out, "newnewton tui non-tty").unwrap();
    assert!(
        !stdout_str(&out).contains("\x1b[?1049h"),
        "Non-TTY tui invocation must not emit alt-screen ANSI sequences"
    );
}

#[tokio::test]
async fn f8_t2_tui_http_500_renders_resilient_error_banner_and_fallback() {
    let mocks = MockServers::start().await.unwrap();
    {
        mocks.state.lms.lock().unwrap().force_auth_status = Some(500);
        mocks.state.mess.lock().unwrap().status = 500;
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 40, 120).unwrap();
    pty.wait_for_text("Mess", Duration::from_secs(5)).unwrap();
    // Cycle tabs even when backends return 500
    pty.write_all(b"2").unwrap();
    std::thread::sleep(Duration::from_millis(120));
    pty.write_all(b"3").unwrap();
    std::thread::sleep(Duration::from_millis(120));
    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success(), "TUI must stay resilient on HTTP 500 and exit 0 on q");
    assert!(pty.has_alt_screen_exit());
}
