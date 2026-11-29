use newnewton_e2e::assertions::{
    assert_exit_failure, assert_exit_success, extract_array, extract_mcp_tool_json,
    find_item_by_text, get_bool, parse_json_stdout,
};
use newnewton_e2e::env::TestEnv;
use newnewton_e2e::fixtures::{self, DEFAULT_TOKEN};
use newnewton_e2e::mocks::MockServers;
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn t3_f1_f6_mcp_assignment_solve_flow() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &[], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();

    let pending = mcp
        .call_tool(2, "get_pending_assignments", json!({}))
        .unwrap();
    let (e1, p1) = extract_mcp_tool_json(&pending).unwrap();
    assert!(!e1);
    assert!(serde_json::to_string(&p1).unwrap().contains("Sum of Primes"));

    let details = mcp
        .call_tool(
            3,
            "get_problem_details",
            json!({"assignment_hash": "assign_01", "question_hash": "q_01"}),
        )
        .unwrap();
    let (e2, p2) = extract_mcp_tool_json(&details).unwrap();
    assert!(!e2);
    assert_eq!(p2["playground_hash"], "pg_01");

    let run = mcp
        .call_tool(
            4,
            "run_playground_code",
            json!({
                "assignment_hash": "assign_01",
                "question_hash": "q_01",
                "source_code": "print(17)",
                "language_id": 71,
                "custom_input": "7\n"
            }),
        )
        .unwrap();
    let (e3, p3) = extract_mcp_tool_json(&run).unwrap();
    assert!(!e3, "run_playground_code error: {}", p3);
    assert_eq!(p3["is_success"], true);

    let sub = mcp
        .call_tool(
            5,
            "submit_assignment_solution",
            json!({
                "assignment_hash": "assign_01",
                "question_hash": "q_01",
                "source_code": "print(17)",
                "language_id": 71,
                "fire_telemetry": false
            }),
        )
        .unwrap();
    let (e4, p4) = extract_mcp_tool_json(&sub).unwrap();
    assert!(!e4, "submit_assignment_solution error: {}", p4);
    assert_eq!(p4["all_test_cases_passing"], true);
}

#[tokio::test]
async fn t3_f1_f7_wrapped_token_via_setup_then_mcp_tools() {
    let mocks = MockServers::start().await.unwrap();
    {
        mocks.state.lms.lock().unwrap().accepted_tokens =
            Some(vec!["tok-wrapped-mcp".to_string()]);
    }
    let env = TestEnv::new().unwrap();

    let setup = env
        .run_cli(
            Some(&mocks),
            &["setup", r#"{"token":"Bearer tok-wrapped-mcp"}"#],
        )
        .unwrap();
    assert_exit_success(&setup, "setup wrapped token").unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &[], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();
    let info = mcp.call_tool(2, "get_user_info", json!({})).unwrap();
    let (is_err, payload) = extract_mcp_tool_json(&info).unwrap();
    assert!(!is_err);
    assert_eq!(payload["username"], "student_e2e");
}

#[tokio::test]
async fn t3_f1_f4_mcp_pending_quizzes_and_get_questions() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &[], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();

    let pq = mcp
        .call_tool(2, "get_pending_quizzes", json!({}))
        .unwrap();
    let (e1, p1) = extract_mcp_tool_json(&pq).unwrap();
    assert!(!e1);
    assert!(serde_json::to_string(&p1)
        .unwrap()
        .contains("quiz-not-started"));

    let qq = mcp
        .call_tool(
            3,
            "get_quiz_questions",
            json!({"course_hash": "lu-psp-lec", "assessment_hash": "quiz-not-started"}),
        )
        .unwrap();
    let (e2, p2) = extract_mcp_tool_json(&qq).unwrap();
    assert!(!e2);
    assert_eq!(p2["solutions_solved_count"], 4);
}

#[tokio::test]
async fn t3_f1_f5_mcp_save_clear_finalize_roundtrip() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut mcp = env.spawn_mcp(Some(&mocks), &[], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();

    let save_resp = mcp
        .call_tool(
            2,
            "save_quiz_answer",
            json!({
                "course_hash": "lu-psp-lec",
                "assessment_hash": "quiz-not-started",
                "question_hash": "live-resp-q1",
                "answer": "C"
            }),
        )
        .unwrap();
    let (es, ps) = extract_mcp_tool_json(&save_resp).unwrap();
    assert!(!es, "save_quiz_answer error: {}", ps);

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
    let (ec, pc) = extract_mcp_tool_json(&clear_resp).unwrap();
    assert!(!ec, "clear_selection error: {}", pc);
    let fin = mcp
        .call_tool(
            4,
            "submit_quiz_answers",
            json!({
                "course_hash": "lu-psp-lec",
                "assessment_hash": "quiz-not-started",
                "answers": [{"question_hash": "live-resp-q1", "answer": "A"}],
                "finalize": true
            }),
        )
        .unwrap();
    let (is_err, payload) = extract_mcp_tool_json(&fin).unwrap();
    assert!(!is_err);
    assert_eq!(payload["finalized"], true);

    let reqs = mocks.lms_requests();
    assert!(reqs.iter().any(|r| r.method == "POST" && r.path.ends_with("/questions/")));
}

#[tokio::test]
async fn t3_f2_f7_mess_cache_in_custom_config_dir_and_cache_clear() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    let out1 = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    assert_exit_success(&out1, "mess populate custom config cache").unwrap();
    assert!(env.cache_file_exists("menu.json"));
    mocks.clear_all_requests();

    let clear = env.run_cli(Some(&mocks), &["cache", "clear"]).unwrap();
    assert_exit_success(&clear, "cache clear").unwrap();
    assert!(!env.cache_file_exists("menu.json"));

    let out2 = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    assert_exit_success(&out2, "mess re-fetch after clear").unwrap();
    assert!(
        !mocks.mess_requests().is_empty(),
        "After cache clear, mess must re-fetch from NEWTON_MESS_URL"
    );
}

#[tokio::test]
async fn t3_f3_f7_setup_wrapped_token_then_attendance_and_persisted_target() {
    let mocks = MockServers::start().await.unwrap();
    {
        mocks.state.lms.lock().unwrap().accepted_tokens =
            Some(vec!["tok-wrapped-123".to_string()]);
    }
    let env = TestEnv::new().unwrap();

    let setup = env
        .run_cli(
            Some(&mocks),
            &["setup", r#"{"token":"Bearer tok-wrapped-123"}"#],
        )
        .unwrap();
    assert_exit_success(&setup, "setup wrapped token").unwrap();

    let cfg = env
        .run_cli(
            Some(&mocks),
            &["config", "set", "attendance_target", "0.85"],
        )
        .unwrap();
    assert_exit_success(&cfg, "config set attendance_target 0.85").unwrap();

    // Run attendance WITHOUT --target or --token; must use persisted key & 0.85 target
    let att = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    let json = parse_json_stdout(&att, "attendance with persisted target 0.85").unwrap();
    let subjects = extract_array(&json, &["subjects", "courses", "items"]).unwrap();
    // S&AI is 13/16 = 81.25% -> fails 85% target
    let sai = find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "S&AI").unwrap();
    assert_eq!(get_bool(sai, &["meets_target", "meetsTarget"]), Some(false));
}

#[tokio::test]
async fn t3_f3_f4_shared_grouping_parity_attendance_and_quizzes() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let att = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    let att_json = parse_json_stdout(&att, "attendance grouping parity").unwrap();
    let att_raw = serde_json::to_string(&att_json).unwrap();

    let qz = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let qz_json = parse_json_stdout(&qz, "quizzes grouping parity").unwrap();
    let qz_raw = serde_json::to_string(&qz_json).unwrap();

    assert!(att_raw.contains("PSP") && qz_raw.contains("PSP"));
}

#[tokio::test]
async fn t3_f4_f5_discover_then_lazy_submit_then_archive() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        let mut q2 = fixtures::default_quiz_questions_4tier();
        q2["questions"] = json!(q2["questions"].as_array().unwrap()[..2].to_vec());
        lms.quiz_questions.insert("quiz-not-started".to_string(), q2);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let list = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let lj = parse_json_stdout(&list, "quizzes discover").unwrap();
    assert!(serde_json::to_string(&lj).unwrap().contains("quiz-not-started"));

    let sub = env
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
                "--json",
            ],
        )
        .unwrap();
    let sj = parse_json_stdout(&sub, "quizzes lazy submit").unwrap();
    assert_eq!(get_bool(&sj, &["finalized", "completed"]), Some(true));

    let arch = env
        .run_cli(
            Some(&mocks),
            &["quizzes", "archive", "quiz-not-started", "--json"],
        )
        .unwrap();
    let aj = parse_json_stdout(&arch, "quizzes archive").unwrap();
    assert!(serde_json::to_string(&aj).unwrap().contains("SUCCESS"));
}

#[tokio::test]
async fn t3_f6_f7_cli_token_flag_overrides_saved_config_for_assignments() {
    let mocks = MockServers::start().await.unwrap();
    {
        mocks.state.lms.lock().unwrap().accepted_tokens = Some(vec!["valid-tok-999".to_string()]);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key("old-bad-tok").unwrap();

    // Without --token, saved expired token gets 401
    let fail = env
        .run_cli(Some(&mocks), &["assignments", "list"])
        .unwrap();
    assert_exit_failure(&fail, "assignments list with expired auth.key").unwrap();

    // With --token override, succeeds
    let ok = env
        .run_cli(
            Some(&mocks),
            &["--token", "valid-tok-999", "assignments", "list", "--json"],
        )
        .unwrap();
    let json = parse_json_stdout(&ok, "assignments list --token override").unwrap();
    assert!(serde_json::to_string(&json).unwrap().contains("Sum of Primes"));
    assert!(mocks
        .lms_requests()
        .iter()
        .any(|r| r.header("authorization") == Some("Bearer valid-tok-999")));
}

#[tokio::test]
async fn t3_f2_f8_tui_mess_tab_day_switch_and_refresh_pty() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 40, 120).unwrap();
    pty.wait_for_text("Mess", Duration::from_secs(5)).unwrap();

    // Update mock chunk and trigger manual refresh ('r')
    {
        let mut mess = mocks.state.mess.lock().unwrap();
        mess.chunk_js = mess.chunk_js.replace("Kanda Poha", "Refreshed Poha Special");
    }
    mocks.clear_all_requests();

    pty.write_all(b"\x1b[C").unwrap();
    std::thread::sleep(Duration::from_millis(120));
    pty.write_all(b"r").unwrap();
    std::thread::sleep(Duration::from_millis(300));

    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success());
    assert!(
        !mocks.mess_requests().is_empty(),
        "Pressing refresh 'r' on Mess tab must hit NEWTON_MESS_URL"
    );
}

#[tokio::test]
async fn t3_f3_f8_tui_attendance_tab_target_preset_switch_pty() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 40, 120).unwrap();
    pty.wait_for_text("Mess", Duration::from_secs(5)).unwrap();

    pty.write_all(b"2").unwrap();
    pty.wait_for_text("PSP", Duration::from_secs(5)).unwrap();
    mocks.clear_all_requests();

    // Switch target preset via 't' -> recomputes locally without extra LMS fetch
    pty.write_all(b"t").unwrap();
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(
        mocks.lms_requests().len(),
        0,
        "Target preset switch in TUI must recompute in-memory without re-fetching LMS"
    );

    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success());
}

#[tokio::test]
async fn t3_f5_f8_tui_quizzes_tab_interactive_solve_pty() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    let mut pty = env.spawn_pty(Some(&mocks), &["tui"], 40, 120).unwrap();
    pty.wait_for_text("Mess", Duration::from_secs(5)).unwrap();

    pty.write_all(b"3").unwrap();
    pty.wait_for_text("PSP Quiz 1", Duration::from_secs(5))
        .unwrap();

    // Open first quiz (Enter) and assert solver modal / question text renders
    let offset_open = pty.raw_len();
    pty.write_all(b"\r").unwrap();
    pty.wait_for_any_text_after(
        offset_open,
        &["binary search", "O(log N)", "Honor Code", "Question"],
        Duration::from_secs(5),
    )
    .unwrap();

    // Exit solver modal back to quiz list and quit cleanly
    let offset_close = pty.raw_len();
    pty.write_all(b"\x1b").unwrap();
    pty.wait_for_any_text_after(offset_close, &["PSP Quiz 1", "Quizzes"], Duration::from_secs(3))
        .unwrap();
    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success());
}
