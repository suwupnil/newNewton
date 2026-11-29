use newnewton_e2e::assertions::{
    assert_exit_success, extract_array, extract_mcp_tool_json, find_item_by_text, get_bool,
    get_f64, get_i64, get_str, parse_json_stdout, stdout_str,
};
use newnewton_e2e::env::TestEnv;
use newnewton_e2e::fixtures::{self, DEFAULT_TOKEN};
use newnewton_e2e::mocks::MockServers;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

// ============================================================================
// F1: Mode Routing & MCP JSON-RPC Parity (5 tests)
// ============================================================================

#[tokio::test]
async fn f1_t1_piped_stdin_auto_routes_to_mcp_initialize() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &[], &[]).unwrap();
    let init = mcp.initialize_default().unwrap();
    assert_eq!(init["jsonrpc"], "2.0");
    assert_eq!(init["id"], 1);
    assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(
        init["result"]["serverInfo"]["name"],
        "newton-lms-mcp-server"
    );

    mcp.close_stdin();
    let status = mcp.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(status.success());
}

#[tokio::test]
async fn f1_t1_explicit_mcp_subcommand_tools_list_all_15() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();

    let list_resp = mcp
        .request(2, "tools/list", None, Duration::from_secs(5))
        .unwrap();
    let tools = list_resp["result"]["tools"]
        .as_array()
        .expect("tools array in tools/list");
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|t| t.get("name").and_then(|v| v.as_str()))
        .collect();

    let expected = [
        "get_course_scope",
        "get_user_coding_style",
        "run_playground_code",
        "submit_assignment_solution",
        "get_pending_assignments",
        "decide_strategy_and_language",
        "get_problem_details",
        "save_editor_code",
        "configure_telemetry",
        "get_pending_quizzes",
        "get_quiz_questions",
        "save_quiz_answer",
        "clear_selection",
        "submit_quiz_answers",
        "get_user_info",
    ];
    for tool_name in expected {
        assert!(
            names.contains(&tool_name),
            "Expected MCP tool {:?} in {:?}",
            tool_name,
            names
        );
    }
    assert_eq!(names.len(), 15, "Expected 15 MCP tools, got {:?}", names);
}

#[tokio::test]
async fn f1_t1_mcp_ping_and_tools_call_get_user_info() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();

    let ping = mcp.request(2, "ping", None, Duration::from_secs(5)).unwrap();
    assert_eq!(ping["id"], 2);
    assert_eq!(ping["result"], json!({}));

    let user_resp = mcp.call_tool(3, "get_user_info", json!({})).unwrap();
    let (is_err, payload) = extract_mcp_tool_json(&user_resp).unwrap();
    assert!(!is_err, "get_user_info returned error: {}", payload);
    assert_eq!(payload["username"], "student_e2e");
    assert_eq!(payload["batch"], "2024-CS-AI");
    let text = serde_json::to_string(&payload).unwrap();
    assert!(text.contains("Ada") && text.contains("Lovelace"));
}

#[test]
fn f1_t1_help_and_version_flags() {
    let env = TestEnv::new().unwrap();

    let help = env.run_cli(None, &["--help"]).unwrap();
    assert_exit_success(&help, "newnewton --help").unwrap();
    let help_out = stdout_str(&help);
    for subcmd in [
        "mess",
        "attendance",
        "quizzes",
        "assignments",
        "setup",
        "whoami",
        "status",
        "config",
        "cache",
        "mcp",
        "tui",
    ] {
        assert!(
            help_out.contains(subcmd),
            "--help output missing subcommand {:?}:\n{}",
            subcmd,
            help_out
        );
    }

    let ver = env.run_cli(None, &["--version"]).unwrap();
    assert_exit_success(&ver, "newnewton --version").unwrap();
    let ver_out = stdout_str(&ver);
    assert!(
        ver_out.contains("newnewton") && ver_out.contains("1."),
        "Unexpected --version output: {}",
        ver_out
    );
}

#[tokio::test]
async fn f1_t1_cli_subcommand_routes_cleanly_under_piped_stdio() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // Stdio is piped (Stdio::null() / non-TTY), yet explicit `whoami --json` must run CLI and exit 0 immediately
    let out = env
        .run_cli(Some(&mocks), &["whoami", "--json"])
        .unwrap();
    let val = parse_json_stdout(&out, "whoami --json under piped stdio").unwrap();
    assert_eq!(get_str(&val, &["username"]), Some("student_e2e"));
}

// ============================================================================
// F2: Mess Menu Scraper, Cache & Classification (6 tests)
// ============================================================================

#[tokio::test]
async fn f2_t1_scrape_unquoted_js_chunk() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    let out = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "mess --day monday --json").unwrap();
    let text = serde_json::to_string(&json).unwrap();
    assert!(text.contains("Kanda Poha"));
    assert!(text.contains("Matar Paneer"));
    assert!(text.contains("Mix Pasta in Red Creamy Sauce"));
    assert!(text.contains("Punjabi Tamatar Dal"));

    let reqs = mocks.mess_requests();
    assert!(
        reqs.iter().any(|r| r.path == "/"),
        "Expected GET / to mess server"
    );
    assert!(
        reqs.iter().any(|r| r.path == fixtures::DEFAULT_CHUNK_PATH),
        "Expected GET {} to mess chunk",
        fixtures::DEFAULT_CHUNK_PATH
    );
    assert!(
        env.cache_file_exists("menu.json"),
        "Expected cache/menu.json to be written"
    );
}

#[tokio::test]
async fn f2_t1_dish_classification_main_vs_staples() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    let out = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "mess classification --json").unwrap();
    let raw = serde_json::to_string(&json).unwrap();

    // Verify both Special/Main and Daily Staples dishes appear
    for expected in [
        "Kanda Poha",
        "Matar Paneer",
        "Curd",
        "Chapati",
        "Cold Milk (D)",
        "Green Salad",
    ] {
        assert!(raw.contains(expected), "Missing dish {:?} in {}", expected, raw);
    }

    // Verify classification buckets exist and separate Special/Main from Daily Staples
    let meals = extract_array(&json, &["meals"])
        .expect("Expected 'meals' array in mess --json output for classification check");
    let mut verified_lunch_buckets = false;
    for meal in meals {
        let mains = extract_array(
            meal,
            &["main", "mains", "specials", "special_items", "special_and_main"],
        )
        .expect("Expected main/specials dish array on each meal");
        let sides = extract_array(
            meal,
            &["side", "sides", "staples", "common_items", "daily_staples"],
        )
        .expect("Expected side/staples dish array on each meal");
        let main_s = serde_json::to_string(mains).unwrap();
        let side_s = serde_json::to_string(sides).unwrap();
        if main_s.contains("Matar Paneer") || side_s.contains("Chapati") {
            assert!(main_s.contains("Matar Paneer"), "Matar Paneer must be in main: {}", main_s);
            assert!(side_s.contains("Chapati"), "Chapati must be in side: {}", side_s);
            assert!(!side_s.contains("Matar Paneer"));
            assert!(!main_s.contains("Chapati"));
            verified_lunch_buckets = true;
        }
    }
    assert!(
        verified_lunch_buckets,
        "Expected lunch meal with Matar Paneer in main and Chapati in side: {}",
        raw
    );

    // Also verify human-readable table mode works cleanly and renders classification headers
    let table_out = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday"])
        .unwrap();
    assert_exit_success(&table_out, "mess --day monday").unwrap();
    let table_txt = stdout_str(&table_out);
    assert!(table_txt.contains("Matar Paneer"));
    assert!(
        table_txt.contains("Special") || table_txt.contains("Main"),
        "Expected Special/Main section header in table:\n{}",
        table_txt
    );
    assert!(
        table_txt.contains("Staples") || table_txt.contains("Daily"),
        "Expected Daily Staples section header in table:\n{}",
        table_txt
    );
}

#[tokio::test]
async fn f2_t1_day_and_meal_filtering() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    let out = env
        .run_cli(
            Some(&mocks),
            &["mess", "--day", "wednesday", "--meal", "dinner", "--json"],
        )
        .unwrap();
    let json = parse_json_stdout(&out, "mess --day wednesday --meal dinner --json").unwrap();
    let s = serde_json::to_string(&json).unwrap();
    assert!(s.contains("Dal Makhni"));
    assert!(s.contains("Tofu Manchurian"));
    assert!(
        !s.contains("Veg Uttapam") && !s.contains("Veg Kofta Curry"),
        "Filtered dinner should not include wednesday breakfast/lunch: {}",
        s
    );
}

#[tokio::test]
async fn f2_t1_cache_hit_skips_network() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    let first = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    assert_exit_success(&first, "first mess fetch").unwrap();
    assert!(!mocks.mess_requests().is_empty());

    mocks.clear_all_requests();

    let second = env
        .run_cli(Some(&mocks), &["mess", "--day", "tuesday", "--json"])
        .unwrap();
    let json = parse_json_stdout(&second, "cached mess tuesday").unwrap();
    assert!(serde_json::to_string(&json)
        .unwrap()
        .contains("Rajma Jammu Style"));
    assert_eq!(
        mocks.mess_requests().len(),
        0,
        "Fresh cache hit must make 0 HTTP requests to NEWTON_MESS_URL"
    );
}

#[tokio::test]
async fn f2_t1_force_refresh_bypasses_fresh_cache() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    let first = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    assert_exit_success(&first, "populate mess cache").unwrap();
    mocks.clear_all_requests();

    // Update mock server JS chunk to contain a brand new special
    {
        let mut mess = mocks.state.mess.lock().unwrap();
        mess.chunk_js = mess
            .chunk_js
            .replace("Matar Paneer", "Paneer Tikka Masala");
    }

    let refreshed = env
        .run_cli(
            Some(&mocks),
            &["mess", "--day", "monday", "--refresh", "--json"],
        )
        .unwrap();
    let json = parse_json_stdout(&refreshed, "mess --refresh --json").unwrap();
    assert!(serde_json::to_string(&json)
        .unwrap()
        .contains("Paneer Tikka Masala"));
    assert!(
        !mocks.mess_requests().is_empty(),
        "--refresh must hit NEWTON_MESS_URL"
    );
}

#[tokio::test]
async fn f2_t1_live_meal_window_detection() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    let out = env.run_cli(Some(&mocks), &["mess", "--json"]).unwrap();
    let json = parse_json_stdout(&out, "mess --json default day").unwrap();
    let txt = serde_json::to_string(&json).unwrap();
    for meal_label in ["Breakfast", "Lunch", "Snacks", "Dinner"] {
        assert!(
            txt.to_lowercase().contains(&meal_label.to_lowercase()),
            "Expected meal {:?} in output: {}",
            meal_label,
            txt
        );
    }
    // Check human table includes time windows from mess-rules.json
    let table = env.run_cli(Some(&mocks), &["mess"]).unwrap();
    assert_exit_success(&table, "mess table").unwrap();
    let table_txt = stdout_str(&table);
    assert!(
        table_txt.contains("07:30") || table_txt.contains("12:00") || table_txt.contains("04:30") || table_txt.contains("07:30 - 09:30"),
        "Expected meal time ranges in table output:\n{}",
        table_txt
    );
}

// ============================================================================
// F3: Attendance Fetching, Grouping & Math (6 tests)
// ============================================================================

#[tokio::test]
async fn f3_t1_active_semester_and_unit_fetch() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    let _json = parse_json_stdout(&out, "attendance --json").unwrap();

    let reqs = mocks.lms_requests();
    assert!(reqs.iter().any(|r| r.path.contains("/api/v2/course/all/applied/")));
    assert!(reqs
        .iter()
        .any(|r| r.path.contains("/api/v2/course/h/sem-2-active/learning_course/all/")));
    assert!(
        !reqs
            .iter()
            .any(|r| r.path.contains("sem-1-inactive") || r.path.contains("sem-old")),
        "Inactive/non-parent semesters must NOT be queried"
    );
}

#[tokio::test]
async fn f3_t1_theory_lab_grouping_and_aliases() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "attendance grouping --json").unwrap();
    let subjects = extract_array(&json, &["subjects", "courses", "items"])
        .expect("subjects array in attendance --json");

    let psp = find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "PSP")
        .expect("PSP grouped subject");
    assert_eq!(get_i64(psp, &["attended", "total_attended"]), Some(26));
    assert_eq!(get_i64(psp, &["held", "total_held", "total"]), Some(30));

    assert!(
        find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "S&AI").is_some(),
        "Expected S&AI alias in {:?}",
        subjects
    );
    assert!(
        find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "Maths I").is_some(),
        "Expected Maths I alias in {:?}",
        subjects
    );
}

#[tokio::test]
async fn f3_t1_skips_and_recovery_math() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "attendance math --json").unwrap();
    let subjects = extract_array(&json, &["subjects", "courses", "items"]).unwrap();

    // PSP: 26/30 at 0.75 -> skips_affordable = 4
    let psp = find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "PSP").unwrap();
    assert_eq!(
        get_i64(psp, &["skips_affordable", "skipsAffordable", "skips"]),
        Some(4)
    );
    assert_eq!(get_bool(psp, &["meets_target", "meetsTarget"]), Some(true));

    // Maths I: 14/20 at 0.75 -> classes_to_recover = 4
    let maths = find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "Maths I").unwrap();
    assert_eq!(
        get_i64(maths, &["classes_to_recover", "classesToRecover", "recover"]),
        Some(4)
    );
    assert_eq!(
        get_bool(maths, &["meets_target", "meetsTarget"]),
        Some(false)
    );
}

#[tokio::test]
async fn f3_t1_target_presets_and_custom_target() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // S&AI is 13/16 = 81.25%
    // At 0.80: meetsTarget=true, skips=0
    let out80 = env
        .run_cli(Some(&mocks), &["attendance", "--target", "0.80", "--json"])
        .unwrap();
    let j80 = parse_json_stdout(&out80, "attendance 0.80").unwrap();
    let s80 = extract_array(&j80, &["subjects", "courses", "items"]).unwrap();
    let sai80 = find_item_by_text(s80, &["name", "short_name", "shortName", "subject", "title"], "S&AI").unwrap();
    assert_eq!(get_bool(sai80, &["meets_target", "meetsTarget"]), Some(true));
    assert_eq!(get_i64(sai80, &["skips_affordable", "skipsAffordable", "skips"]), Some(0));

    // At 0.85: (0.85*16 - 13)/0.15 = 0.6/0.15 = 4 classes to recover
    let out85 = env
        .run_cli(Some(&mocks), &["attendance", "--target", "0.85", "--json"])
        .unwrap();
    let j85 = parse_json_stdout(&out85, "attendance 0.85").unwrap();
    let s85 = extract_array(&j85, &["subjects", "courses", "items"]).unwrap();
    let sai85 = find_item_by_text(s85, &["name", "short_name", "shortName", "subject", "title"], "S&AI").unwrap();
    assert_eq!(get_bool(sai85, &["meets_target", "meetsTarget"]), Some(false));
    assert_eq!(
        get_i64(sai85, &["classes_to_recover", "classesToRecover", "recover"]),
        Some(4)
    );

    // Custom 0.65: floor(13/0.65) - 16 = 20 - 16 = 4 skips
    let out65 = env
        .run_cli(Some(&mocks), &["attendance", "--target", "0.65", "--json"])
        .unwrap();
    let j65 = parse_json_stdout(&out65, "attendance 0.65").unwrap();
    let s65 = extract_array(&j65, &["subjects", "courses", "items"]).unwrap();
    let sai65 = find_item_by_text(s65, &["name", "short_name", "shortName", "subject", "title"], "S&AI").unwrap();
    assert_eq!(get_bool(sai65, &["meets_target", "meetsTarget"]), Some(true));
    assert_eq!(
        get_i64(sai65, &["skips_affordable", "skipsAffordable", "skips"]),
        Some(4)
    );
}

#[tokio::test]
async fn f3_t1_missed_lectures_theory_lab_breakdown() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["attendance", "--missed", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "attendance --missed --json").unwrap();
    let raw = serde_json::to_string(&json).unwrap();
    assert!(raw.contains("Recursion & Backtracking"));
    assert!(raw.contains("Binary Search Trees"));
    assert!(raw.contains("Pointers Lab"));
    assert!(
        raw.contains("waived") && raw.contains("true"),
        "Expected attendance_waived preserved in missed output: {}",
        raw
    );
    // Newest missed theory lecture (2026-11-20) appears before older (2026-11-18)
    let pos_rec = raw.find("Recursion & Backtracking").unwrap();
    let pos_bst = raw.find("Binary Search Trees").unwrap();
    assert!(
        pos_rec < pos_bst,
        "Missed lectures should be sorted newest-first"
    );
}

#[tokio::test]
async fn f3_t1_at_risk_ordering_and_overall_pct() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "attendance ordering --json").unwrap();
    let subjects = extract_array(&json, &["subjects", "courses", "items"]).unwrap();

    // Maths I (14/20 = 70% < 75%) is at-risk and must appear before PSP (26/30 = 86.7%)
    let idx_maths = subjects
        .iter()
        .position(|s| serde_json::to_string(s).unwrap().contains("Maths I"))
        .expect("Maths I present");
    let idx_psp = subjects
        .iter()
        .position(|s| serde_json::to_string(s).unwrap().contains("PSP"))
        .expect("PSP present");
    assert!(
        idx_maths < idx_psp,
        "At-risk Maths I (idx {}) must appear before safe PSP (idx {})",
        idx_maths,
        idx_psp
    );

    // Overall: PSP (26/30) + Maths (14/20) + S&AI (13/16) + Robotics Lab (9/10) = 62/76 = 81.5789%
    let pct_keys = [
        "overall_percentage",
        "overallPercentage",
        "overall_pct",
        "overall",
        "total_percentage",
    ];
    let pct = get_f64(&json, &pct_keys)
        .or_else(|| json.get("summary").and_then(|s| get_f64(s, &pct_keys)))
        .unwrap_or_else(|| {
            panic!(
                "Expected overall percentage field in attendance --json output: {}",
                json
            )
        });
    assert!(
        (pct - 81.58).abs() < 0.2 || (pct - 0.8158).abs() < 0.01,
        "Expected overall percentage ~81.58% (or 0.8158), got {}",
        pct
    );
}

// ============================================================================
// F4: Quiz Discovery, 4-Tier Matching & XP (6 tests)
// ============================================================================

#[tokio::test]
async fn f4_t1_parent_admin_container_filtering() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "quizzes list --json").unwrap();
    let raw = serde_json::to_string(&json).unwrap();
    assert!(raw.contains("PSP Quiz 1: Loops & Conditionals"));
    assert!(!raw.contains("Hidden Orientation"));

    // Verify non-parent container sem-old / prog-non-parent was never queried for assessments
    let reqs = mocks.lms_requests();
    assert!(
        !reqs
            .iter()
            .any(|r| r.path.contains("sem-old") || r.path.contains("prog-non-parent")),
        "Non-parent container must be filtered out before assessment queries"
    );
}

#[tokio::test]
async fn f4_t1_unsubmitted_filtering_and_attempt_status() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "quizzes list filtering").unwrap();
    let quizzes = extract_array(&json, &["quizzes", "assessments", "items"]).unwrap();

    let q1 = find_item_by_text(quizzes, &["title", "assessment_hash", "hash"], "quiz-not-started")
        .or_else(|| find_item_by_text(quizzes, &["title"], "PSP Quiz 1"))
        .expect("quiz-not-started present");
    assert_eq!(
        get_str(q1, &["attempt_status", "attemptStatus"]),
        Some("NOT_STARTED")
    );

    let q2 = find_item_by_text(quizzes, &["title", "assessment_hash", "hash"], "quiz-past-deadline")
        .or_else(|| find_item_by_text(quizzes, &["title"], "PSP Lab Quiz"))
        .expect("quiz-past-deadline present");
    assert_eq!(
        get_str(q2, &["attempt_status", "attemptStatus"]),
        Some("IN_PROGRESS")
    );

    assert!(
        find_item_by_text(quizzes, &["title", "assessment_hash", "hash"], "Completed Quiz").is_none(),
        "Completed quiz must be excluded"
    );
}

#[tokio::test]
async fn f4_t1_deadline_xp_halving() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "quizzes xp halving").unwrap();
    let quizzes = extract_array(&json, &["quizzes", "assessments", "items"]).unwrap();

    let active = find_item_by_text(quizzes, &["title"], "PSP Quiz 1").unwrap();
    assert_eq!(get_i64(active, &["max_xp", "maxXp", "maxXP"]), Some(100));
    assert_eq!(
        get_bool(active, &["is_past_deadline", "isPastDeadline"]),
        Some(false)
    );

    let past = find_item_by_text(quizzes, &["title"], "PSP Lab Quiz").unwrap();
    assert_eq!(get_i64(past, &["max_xp", "maxXp", "maxXP"]), Some(25));
    assert_eq!(
        get_bool(past, &["is_past_deadline", "isPastDeadline"]),
        Some(true)
    );
}

#[tokio::test]
async fn f4_t1_subject_grouping_and_solvable_sorting() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "quizzes sorting").unwrap();
    let quizzes = extract_array(&json, &["quizzes", "assessments", "items"]).unwrap();

    // quiz-not-started is in Supabase (has_answers_revealed: true); quiz-past-deadline is NOT
    let idx_solvable = quizzes
        .iter()
        .position(|q| serde_json::to_string(q).unwrap().contains("PSP Quiz 1"))
        .unwrap();
    let idx_unsolved = quizzes
        .iter()
        .position(|q| serde_json::to_string(q).unwrap().contains("PSP Lab Quiz"))
        .unwrap();
    assert!(
        idx_solvable < idx_unsolved,
        "Solvable quiz must be sorted before unsolved quiz"
    );
    let solvable = &quizzes[idx_solvable];
    assert_eq!(
        get_bool(solvable, &["has_solution", "hasSolution", "has_answers_in_db"]),
        Some(true)
    );
}

#[tokio::test]
async fn f4_t1_four_tier_question_matching() {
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
                "course_hash": "lu-psp-lec",
                "assessment_hash": "quiz-not-started"
            }),
        )
        .unwrap();
    let (is_err, payload) = extract_mcp_tool_json(&resp).unwrap();
    assert!(!is_err, "get_quiz_questions error: {}", payload);
    assert_eq!(payload["solutions_solved_count"], 4);
    assert_eq!(payload["unsolved_count"], 0);
    let qs = payload["questions"].as_array().unwrap();
    assert_eq!(qs.len(), 4);
    for q in qs {
        let action = q["action_needed"]
            .as_str()
            .expect("action_needed must be string");
        assert!(
            action.starts_with("USE_NEWNEWTON_SOLUTION"),
            "Expected USE_NEWNEWTON_SOLUTION prefix, got {:?}",
            action
        );
    }
    // Verify each tier resolved to its distinct DB question (despite reordered DB indices)
    assert_eq!(qs[0]["solution"]["suggested_answer"], "A");
    assert_eq!(qs[1]["solution"]["suggested_answer"], "B");
    assert_eq!(qs[2]["solution"]["suggested_answer"], "C");
    assert_eq!(qs[3]["solution"]["suggested_answer"], "42");
}

#[tokio::test]
async fn f4_t1_shuffled_options_and_puzzle_resolution() {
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
                "course_hash": "lu-psp-lec",
                "assessment_hash": "quiz-not-started"
            }),
        )
        .unwrap();
    let (is_err, payload) = extract_mcp_tool_json(&resp).unwrap();
    assert!(!is_err, "get_quiz_questions error: {}", payload);
    let qs = payload["questions"].as_array().unwrap();

    // Q1: Supabase had O(log N) at C, live LMS shuffled O(log N) to A
    assert_eq!(qs[0]["solution"]["suggested_answer"], "A");
    // Q4: Type 2 numerical puzzle -> "42"
    assert_eq!(qs[3]["solution"]["suggested_answer"], "42");
}

// ============================================================================
// F5: Quiz Solving, Viewed Ping, Lazy Submit & Archival (6 tests)
// ============================================================================

#[tokio::test]
async fn f5_t1_honor_code_ack_and_new_attempt() {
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
                "course_hash": "lu-psp-lec",
                "assessment_hash": "quiz-not-started"
            }),
        )
        .unwrap();
    let (is_err, _) = extract_mcp_tool_json(&resp).unwrap();
    assert!(!is_err);

    let reqs = mocks.lms_requests();
    let honor_idx = reqs
        .iter()
        .position(|r| r.method == "POST" && r.path.contains("/honor_code/"))
        .expect("POST honor_code expected");
    let q_idx = reqs
        .iter()
        .position(|r| r.method == "GET" && r.path.contains("/questions/"))
        .expect("GET questions expected");
    assert!(
        honor_idx < q_idx,
        "Honor code POST must precede GET /questions/"
    );
}

#[tokio::test]
async fn f5_t1_viewed_ping_before_save_and_draft_mode() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // Draft mode via CLI (no --finalize)
    let out = env
        .run_cli(Some(&mocks), &["quizzes", "submit", "quiz-not-started"])
        .unwrap();
    assert_exit_success(&out, "quizzes submit draft").unwrap();

    let reqs = mocks.lms_requests();
    let q_posts: Vec<_> = reqs
        .iter()
        .filter(|r| r.method == "POST" && r.path.ends_with("/question/"))
        .collect();
    assert!(
        q_posts.len() >= 2,
        "Expected viewed pings + answer saves, got {}",
        q_posts.len()
    );

    // At least one viewed ping without "value" precedes a save with "value" for live-resp-q1
    let ping_idx = q_posts
        .iter()
        .position(|r| {
            r.body_json
                .as_ref()
                .map(|b| b["hash"] == "live-resp-q1" && b.get("value").is_none())
                .unwrap_or(false)
        })
        .expect("Expected viewed ping {hash: live-resp-q1} without value");
    let save_idx = q_posts
        .iter()
        .position(|r| {
            r.body_json
                .as_ref()
                .map(|b| b["hash"] == "live-resp-q1" && b.get("value").is_some())
                .unwrap_or(false)
        })
        .expect("Expected save payload {hash: live-resp-q1, value: ...}");
    assert!(ping_idx < save_idx, "Viewed ping must precede answer save");

    // Draft mode must NOT call POST .../questions/?auto_submit=false
    assert!(
        !reqs
            .iter()
            .any(|r| r.method == "POST" && r.path.ends_with("/questions/")),
        "Draft submit must not finalize quiz"
    );
}

#[tokio::test]
async fn f5_t1_save_single_and_clear_selection() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();

    let save_resp = mcp
        .call_tool(
            2,
            "save_quiz_answer",
            json!({
                "course_hash": "lu-psp-lec",
                "assessment_hash": "quiz-not-started",
                "question_hash": "live-resp-q1",
                "answer": "B"
            }),
        )
        .unwrap();
    let (is_err, _) = extract_mcp_tool_json(&save_resp).unwrap();
    assert!(!is_err);

    let clear_resp = mcp
        .call_tool(
            3,
            "clear_selection",
            json!({
                "course_hash": "lu-psp-lec",
                "assessment_hash": "quiz-not-started",
                "question_hash": "live-resp-q1"
            }),
        )
        .unwrap();
    let (is_err2, _) = extract_mcp_tool_json(&clear_resp).unwrap();
    assert!(!is_err2);

    let posts: Vec<_> = mocks
        .lms_requests()
        .into_iter()
        .filter(|r| r.method == "POST" && r.path.ends_with("/question/"))
        .collect();
    assert!(posts.iter().any(|r| {
        r.body_json
            .as_ref()
            .map(|b| b["hash"] == "live-resp-q1" && b["value"] == "B" && b["input_answer"] == "B")
            .unwrap_or(false)
    }));
    assert!(posts.iter().any(|r| {
        r.body_json
            .as_ref()
            .map(|b| b["hash"] == "live-resp-q1" && b["value"].is_null() && b["input_answer"].is_null())
            .unwrap_or(false)
    }));
}

#[tokio::test]
async fn f5_t1_finalize_quiz_submission() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(
            Some(&mocks),
            &["quizzes", "submit", "quiz-not-started", "--finalize", "--json"],
        )
        .unwrap();
    let json = parse_json_stdout(&out, "quizzes submit --finalize").unwrap();
    assert_eq!(get_bool(&json, &["finalized", "completed"]), Some(true));

    assert!(mocks.lms_requests().iter().any(|r| {
        r.method == "POST"
            && r.path.ends_with("/questions/")
            && r.query.contains("auto_submit=false")
    }));
}

#[tokio::test]
async fn f5_t1_lazy_submit_pacing_delay_and_entropy() {
    let mocks = MockServers::start().await.unwrap();
    // Replace quiz-not-started with a 2-question quiz for fast deterministic timing
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        let mut q2 = fixtures::default_quiz_questions_4tier();
        q2["questions"] = json!(q2["questions"].as_array().unwrap()[..2].to_vec());
        lms.quiz_questions.insert("quiz-not-started".to_string(), q2);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let start = Instant::now();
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
                "0",
                "--finalize",
            ],
        )
        .unwrap();
    let elapsed = start.elapsed();
    assert_exit_success(&out, "quizzes submit --lazy").unwrap();
    assert!(
        elapsed >= Duration::from_millis(1800),
        "Expected >= 1.8s elapsed for 2 questions at delay=1s, got {:?}",
        elapsed
    );

    let reqs = mocks.lms_requests();
    let fin_idx = reqs
        .iter()
        .position(|r| r.method == "POST" && r.path.ends_with("/questions/"))
        .expect("finalize POST");
    let last_q_idx = reqs
        .iter()
        .rposition(|r| r.method == "POST" && r.path.ends_with("/question/"))
        .expect("question save POST");
    assert!(last_q_idx < fin_idx, "All question saves must precede finalize");
}

#[tokio::test]
async fn f5_t1_archival_archive_one_and_sync_all() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let arch = env
        .run_cli(
            Some(&mocks),
            &["quizzes", "archive", "quiz-not-started", "--json"],
        )
        .unwrap();
    let arch_json = parse_json_stdout(&arch, "quizzes archive").unwrap();
    assert_eq!(get_str(&arch_json, &["status"]), Some("SUCCESS"));

    let sync = env
        .run_cli(Some(&mocks), &["quizzes", "sync", "--json"])
        .unwrap();
    let sync_json = parse_json_stdout(&sync, "quizzes sync").unwrap();
    assert_eq!(get_str(&sync_json, &["status"]), Some("SUCCESS"));

    let edge_reqs = mocks.supabase_edge_requests();
    assert!(edge_reqs.iter().any(|r| {
        r.body_json
            .as_ref()
            .map(|b| b["action"] == "ARCHIVE_ONE" && b["assessmentHash"] == "quiz-not-started")
            .unwrap_or(false)
    }));
    assert!(edge_reqs.iter().any(|r| {
        r.body_json
            .as_ref()
            .map(|b| b["action"] == "SYNC_ALL")
            .unwrap_or(false)
    }));
}

// ============================================================================
// F6: Assignments, Scope, Style & Judge0 (5 tests)
// ============================================================================

#[tokio::test]
async fn f6_t1_assignments_list_json_and_subject_filter() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(Some(&mocks), &["assignments", "list", "--json"])
        .unwrap();
    let json = parse_json_stdout(&out, "assignments list --json").unwrap();
    let txt = serde_json::to_string(&json).unwrap();
    assert!(txt.contains("Sum of Primes"));

    let filtered = env
        .run_cli(
            Some(&mocks),
            &["assignments", "list", "--subject", "PSP", "--json"],
        )
        .unwrap();
    let fjson = parse_json_stdout(&filtered, "assignments list --subject PSP").unwrap();
    let ftxt = serde_json::to_string(&fjson).unwrap();
    assert!(ftxt.contains("Sum of Primes"));
    assert!(!ftxt.contains("Matrix Trace"));

    // Table mode
    let tbl = env.run_cli(Some(&mocks), &["assignments", "list"]).unwrap();
    assert_exit_success(&tbl, "assignments list table").unwrap();
    assert!(stdout_str(&tbl).contains("Sum of Primes"));
}

#[tokio::test]
async fn f6_t1_assignments_show_problem_details() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out = env
        .run_cli(
            Some(&mocks),
            &["assignments", "show", "assign_01", "q_01", "--json"],
        )
        .unwrap();
    let json = parse_json_stdout(&out, "assignments show --json").unwrap();
    let txt = serde_json::to_string(&json).unwrap();
    assert!(txt.contains("pg_01"));
    assert!(txt.contains("Sum of Primes"));
    assert!(!txt.contains("<strong>"), "HTML tags should be stripped: {}", txt);
    assert!(txt.contains("Sample 1") || txt.contains("\"input\":\"7\""));
}

#[tokio::test]
async fn f6_t1_assignments_scope_and_style() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let scope = env
        .run_cli(Some(&mocks), &["assignments", "scope", "--json"])
        .unwrap();
    let sjson = parse_json_stdout(&scope, "assignments scope --json").unwrap();
    let stxt = serde_json::to_string(&sjson).unwrap();
    assert!(stxt.contains("Loops") && stxt.contains("1D Arrays"));

    let style = env
        .run_cli(Some(&mocks), &["assignments", "style", "--json"])
        .unwrap();
    let stjson = parse_json_stdout(&style, "assignments style --json").unwrap();
    let sttxt = serde_json::to_string(&stjson).unwrap();
    assert!(sttxt.contains("Python") || sttxt.contains("style"));
    assert!(mocks
        .lms_requests()
        .iter()
        .any(|r| r.path.contains("/assignment/all/") && r.query.contains("attempt_statuses=3")));
}

#[tokio::test]
async fn f6_t1_assignments_run_judge0_polling() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let sol = env
        .write_workdir_file("sol.py", "print(17)\n")
        .unwrap();
    let sol_str = sol.to_str().unwrap();

    let out = env
        .run_cli(
            Some(&mocks),
            &[
                "assignments",
                "run",
                "assign_01",
                "q_01",
                "--file",
                sol_str,
                "--lang",
                "71",
                "--stdin",
                "7\n",
                "--json",
            ],
        )
        .unwrap();
    let json = parse_json_stdout(&out, "assignments run --json").unwrap();
    let txt = serde_json::to_string(&json).unwrap();
    assert!(txt.contains("Accepted") || txt.contains("17"));

    let j_reqs = mocks.judge0_requests();
    assert!(j_reqs.iter().any(|r| r.method == "POST" && r.path.starts_with("/submissions")));
    let polls = j_reqs
        .iter()
        .filter(|r| r.method == "GET" && r.path.contains("tok_1"))
        .count();
    assert!(polls >= 2, "Expected Judge0 status 1 -> 3 poll sequence");
}

#[tokio::test]
async fn f6_t1_assignments_submit_lms_polling() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let sol = env
        .write_workdir_file("sol.py", "print(17)\n")
        .unwrap();
    let sol_str = sol.to_str().unwrap();

    let out = env
        .run_cli(
            Some(&mocks),
            &[
                "assignments",
                "submit",
                "assign_01",
                "q_01",
                "--file",
                sol_str,
                "--lang",
                "71",
                "--json",
            ],
        )
        .unwrap();
    let json = parse_json_stdout(&out, "assignments submit --json").unwrap();
    assert_eq!(
        get_bool(&json, &["all_test_cases_passing", "allTestCasesPassing"]),
        Some(true)
    );

    let reqs = mocks.lms_requests();
    assert!(reqs.iter().any(|r| {
        r.method == "PATCH"
            && r.path.contains("/playground/coding/h/pg_01/")
            && r.query.contains("run_hidden_test_cases=true")
    }));
    let latest_polls = reqs
        .iter()
        .filter(|r| r.path.contains("/latest_submission/"))
        .count();
    assert!(
        latest_polls >= 3,
        "Expected initial check + processing poll + terminal poll (>=3), got {}",
        latest_polls
    );
}

// ============================================================================
// F7: Setup, Auth Unwrapping, Config, Status & Cache (5 tests)
// ============================================================================

#[tokio::test]
async fn f7_t1_setup_verifies_and_persists_0600_key_and_mcp_json() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_cursor_mcp_json(
        r#"{"mcpServers":{"other":{"command":"echo"},"newnewton":{"command":"newnewton","env":{"NEWTON_ENABLE_TELEMETRY":"true"}}}}"#,
    )
    .unwrap();

    // Run without NEWTON_CONFIG_DIR so setup persists into isolated $HOME/.config/newton/auth.key
    // and updates isolated $HOME/.cursor/mcp.json.
    let out = env
        .run_cli_without_config_dir(Some(&mocks), &["setup", "tok_valid_123"])
        .unwrap();
    assert_exit_success(&out, "setup tok_valid_123").unwrap();

    assert_eq!(
        std::fs::read_to_string(env.home_auth_key_path())
            .unwrap()
            .trim(),
        "tok_valid_123"
    );
    #[cfg(unix)]
    assert_eq!(env.home_auth_key_mode().unwrap(), 0o600);

    let cursor_raw = env.read_cursor_mcp_json().unwrap();
    let cursor_json: Value = serde_json::from_str(&cursor_raw).unwrap();
    assert_eq!(
        cursor_json["mcpServers"]["newnewton"]["env"]["NEWTON_AUTH_TOKEN"],
        "tok_valid_123"
    );
    assert!(
        cursor_json["mcpServers"]["newnewton"]["env"]
            .get("NEWTON_ENABLE_TELEMETRY")
            .is_none(),
        "Legacy NEWTON_ENABLE_TELEMETRY must be stripped"
    );
    assert_eq!(cursor_json["mcpServers"]["other"]["command"], "echo");
}

#[tokio::test]
async fn f7_t1_auth_token_unwrapping_bearer_quotes_nested_json() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    let variants = [
        "Bearer tok_unwrap_1",
        r#"{"token":"tok_unwrap_1"}"#,
        r#"{"authToken":"{\"access_token\":\"Bearer tok_unwrap_1\"}"}"#,
    ];

    for variant in variants {
        mocks.clear_all_requests();
        let out = env
            .run_cli(Some(&mocks), &["--token", variant, "whoami", "--json"])
            .unwrap();
        assert_exit_success(&out, &format!("whoami --token {}", variant)).unwrap();

        let reqs = mocks.lms_requests();
        assert!(
            reqs.iter()
                .any(|r| r.header("authorization") == Some("Bearer tok_unwrap_1")),
            "Expected unwrapped Bearer tok_unwrap_1 for input {:?}",
            variant
        );
    }
}

#[tokio::test]
async fn f7_t1_whoami_json_and_table() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out_json = env
        .run_cli(Some(&mocks), &["whoami", "--json"])
        .unwrap();
    let j = parse_json_stdout(&out_json, "whoami --json").unwrap();
    assert_eq!(get_str(&j, &["username"]), Some("student_e2e"));
    assert_eq!(get_str(&j, &["batch"]), Some("2024-CS-AI"));

    let out_tbl = env.run_cli(Some(&mocks), &["whoami"]).unwrap();
    assert_exit_success(&out_tbl, "whoami table").unwrap();
    let s = stdout_str(&out_tbl);
    assert!(s.contains("student_e2e") && s.contains("Ada"));
}

#[tokio::test]
async fn f7_t1_status_and_1h_github_release_cache() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let out1 = env
        .run_cli(Some(&mocks), &["status", "--json"])
        .unwrap();
    let j1 = parse_json_stdout(&out1, "status #1").unwrap();
    assert!(serde_json::to_string(&j1).unwrap().contains("v1.5.0"));
    assert_eq!(mocks.github_requests().len(), 1);
    assert!(env.cache_file_exists("update.json"));

    let out2 = env
        .run_cli(Some(&mocks), &["status", "--json"])
        .unwrap();
    let _j2 = parse_json_stdout(&out2, "status #2").unwrap();
    assert_eq!(
        mocks.github_requests().len(),
        1,
        "Second status call within 1h must reuse cache/update.json"
    );
}

#[tokio::test]
async fn f7_t1_config_set_get_and_cache_clear_preserves_auth() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let set_out = env
        .run_cli(
            Some(&mocks),
            &["config", "set", "attendance_target", "0.85"],
        )
        .unwrap();
    assert_exit_success(&set_out, "config set attendance_target 0.85").unwrap();
    let settings = env.read_settings_json().unwrap();
    assert!(
        serde_json::to_string(&settings).unwrap().contains("0.85"),
        "settings.json should contain 0.85: {}",
        settings
    );

    for name in ["menu.json", "attendance.json", "quizzes.json", "update.json"] {
        env.write_cache_file(name, &json!({"cached": true})).unwrap();
    }

    let clear_out = env
        .run_cli(Some(&mocks), &["cache", "clear"])
        .unwrap();
    assert_exit_success(&clear_out, "cache clear").unwrap();

    for name in ["menu.json", "attendance.json", "quizzes.json", "update.json"] {
        assert!(!env.cache_file_exists(name), "cache/{} should be removed", name);
    }
    assert_eq!(env.read_auth_key().unwrap(), DEFAULT_TOKEN);
    assert!(env.settings_path().exists());
}

// ============================================================================
// F8: Interactive TUI Dashboard (PTY) (5 tests)
// ============================================================================

#[tokio::test]
async fn f8_t1_tty_default_and_tui_subcommand_render_tabs() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    for args in [&[][..], &["tui"][..]] {
        let mut pty = env.spawn_pty(Some(&mocks), args, 40, 120).unwrap();
        let screen = pty
            .wait_for_text("Settings", Duration::from_secs(5))
            .unwrap();
        for tab in ["Mess", "Attendance", "Quizzes", "Assignments", "Settings"] {
            assert!(
                screen.contains(tab),
                "Missing tab {:?} in TUI screen:\n{}",
                tab,
                screen
            );
        }
        assert!(pty.has_alt_screen_enter(), "Expected \\x1b[?1049h");
        pty.write_all(b"q").unwrap();
        let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
        assert!(st.success());
    }
}

#[tokio::test]
async fn f8_t1_tab_switching_number_keys_and_tab_key() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 40, 120).unwrap();
    pty.wait_for_text("Mess", Duration::from_secs(5)).unwrap();

    pty.write_all(b"2").unwrap();
    pty.wait_for_text("PSP", Duration::from_secs(5)).unwrap();

    pty.write_all(b"3").unwrap();
    pty.wait_for_text("PSP Quiz 1", Duration::from_secs(5))
        .unwrap();

    pty.write_all(b"4").unwrap();
    pty.wait_for_text("Sum of Primes", Duration::from_secs(5))
        .unwrap();

    pty.write_all(b"5").unwrap();
    pty.wait_for_text("student_e2e", Duration::from_secs(5))
        .unwrap();

    pty.write_all(b"\t").unwrap();
    pty.wait_for_text("Breakfast", Duration::from_secs(5))
        .unwrap();

    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success());
}

#[tokio::test]
async fn f8_t1_help_modal_open_and_dismiss() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 40, 120).unwrap();
    pty.wait_for_text("Mess", Duration::from_secs(5)).unwrap();

    pty.write_all(b"?").unwrap();
    let help = pty.wait_for_text("Quit", Duration::from_secs(5)).unwrap();
    assert!(help.contains("Tab") || help.contains("Help"));

    pty.write_all(b"\x1b").unwrap();
    std::thread::sleep(Duration::from_millis(120));
    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success());
}

#[tokio::test]
async fn f8_t1_quit_q_restores_alt_screen_and_cursor() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 40, 120).unwrap();
    pty.wait_for_text("Mess", Duration::from_secs(5)).unwrap();
    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success());
    assert!(pty.has_alt_screen_enter(), "Expected alt-screen enter");
    assert!(pty.has_alt_screen_exit(), "Expected alt-screen exit \\x1b[?1049l");
    assert!(pty.has_cursor_show(), "Expected cursor show \\x1b[?25h");
}

#[tokio::test]
async fn f8_t1_attendance_target_toggle_and_mess_day_navigation() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // TestEnv runs with TZ=UTC; compute today's UTC weekday (Mon=0..Sun=6) and the next day's dish
    let days_since_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 86400;
    let today_mon0 = ((days_since_epoch + 3) % 7) as usize;
    let next_day_dishes = [
        ("Monday", "Kanda Poha"),
        ("Tuesday", "Rajma Jammu Style"),
        ("Wednesday", "Veg Uttapam"),
        ("Thursday", "Missal with Farsan"),
        ("Friday", "Ajwaini Poori"),
        ("Saturday", "Palak Chana Curry"),
        ("Sunday", "Pyaz Paratha"),
    ];
    let (next_day_name, next_day_dish) = next_day_dishes[(today_mon0 + 1) % 7];

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 40, 120).unwrap();
    pty.wait_for_text("Breakfast", Duration::from_secs(5))
        .unwrap();

    // Navigate Mess day using Right arrow -> verify next day's name or dish renders
    let offset_mess = pty.raw_len();
    pty.write_all(b"\x1b[C").unwrap();
    pty.wait_for_any_text_after(
        offset_mess,
        &[next_day_name, next_day_dish],
        Duration::from_secs(3),
    )
    .unwrap();

    // Switch to Attendance tab and verify subject renders
    pty.write_all(b"2").unwrap();
    pty.wait_for_text("Maths I", Duration::from_secs(5)).unwrap();

    // Toggle target preset ('t') -> verify updated target percentage renders (80% or 85%)
    let offset_att = pty.raw_len();
    pty.write_all(b"t").unwrap();
    pty.wait_for_any_text_after(offset_att, &["80%", "85%", "Target"], Duration::from_secs(3))
        .unwrap();

    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success());
}
