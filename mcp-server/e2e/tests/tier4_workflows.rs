use newnewton_e2e::assertions::{
    assert_exit_failure, assert_exit_success, extract_array, extract_mcp_tool_json,
    find_item_by_text, get_bool, get_i64, parse_json_stdout, stdout_str,
};
use newnewton_e2e::env::TestEnv;
use newnewton_e2e::fixtures::{self, DEFAULT_TOKEN};
use newnewton_e2e::mocks::MockServers;
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn t4_wf1_morning_campus_checkin() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    // 1. Setup token
    let setup = env
        .run_cli(Some(&mocks), &["setup", DEFAULT_TOKEN])
        .unwrap();
    assert_exit_success(&setup, "wf1 setup").unwrap();
    #[cfg(unix)]
    assert_eq!(env.auth_key_mode().unwrap(), 0o600);

    // 2. Check today's mess menu
    let mess = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    let mj = parse_json_stdout(&mess, "wf1 mess").unwrap();
    assert!(serde_json::to_string(&mj).unwrap().contains("Kanda Poha"));
    assert!(env.cache_file_exists("menu.json"));

    // 3. Check attendance at default 75% and stricter 80% + missed breakdown
    let att80 = env
        .run_cli(
            Some(&mocks),
            &["attendance", "--target", "0.80", "--missed", "--json"],
        )
        .unwrap();
    let aj = parse_json_stdout(&att80, "wf1 attendance 0.80").unwrap();
    let subjects = extract_array(&aj, &["subjects", "courses", "items"]).unwrap();
    let psp = find_item_by_text(subjects, &["name", "short_name", "shortName", "subject", "title"], "PSP").unwrap();
    assert_eq!(get_i64(psp, &["attended", "total_attended"]), Some(26));
    assert_eq!(get_i64(psp, &["held", "total_held", "total"]), Some(30));
    assert!(serde_json::to_string(&aj)
        .unwrap()
        .contains("Recursion & Backtracking"));

    // 4. Verify whoami & status
    let whoami = env
        .run_cli(Some(&mocks), &["whoami", "--json"])
        .unwrap();
    let wj = parse_json_stdout(&whoami, "wf1 whoami").unwrap();
    assert_eq!(wj["username"], "student_e2e");

    let status = env
        .run_cli(Some(&mocks), &["status", "--json"])
        .unwrap();
    let sj = parse_json_stdout(&status, "wf1 status").unwrap();
    assert!(serde_json::to_string(&sj).unwrap().contains("v1.5.0"));
}

#[tokio::test]
async fn t4_wf2_end_to_end_automated_quiz_and_archival() {
    let mocks = MockServers::start().await.unwrap();
    {
        let mut lms = mocks.state.lms.lock().unwrap();
        let mut q2 = fixtures::default_quiz_questions_4tier();
        q2["questions"] = json!(q2["questions"].as_array().unwrap()[..2].to_vec());
        lms.quiz_questions.insert("quiz-not-started".to_string(), q2);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // 1. Discover pending quizzes
    let list1 = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let lj1 = parse_json_stdout(&list1, "wf2 initial list").unwrap();
    assert!(serde_json::to_string(&lj1)
        .unwrap()
        .contains("quiz-not-started"));

    // 2. Inspect mixed-tier / shuffled options via MCP
    let mut mcp = env.spawn_mcp(Some(&mocks), &["mcp"], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();
    let qq = mcp
        .call_tool(
            2,
            "get_quiz_questions",
            json!({"course_hash": "lu-psp-lec", "assessment_hash": "quiz-not-started"}),
        )
        .unwrap();
    let (is_err, qp) = extract_mcp_tool_json(&qq).unwrap();
    assert!(!is_err, "get_quiz_questions error: {}", qp);
    assert_eq!(qp["questions"][0]["solution"]["suggested_answer"], "A");

    // 3. Lazy submit with finalize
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
    let sj = parse_json_stdout(&sub, "wf2 lazy submit finalize").unwrap();
    assert_eq!(get_bool(&sj, &["finalized", "completed"]), Some(true));

    // 4. Archive + Sync All
    let arch = env
        .run_cli(
            Some(&mocks),
            &["quizzes", "archive", "quiz-not-started", "--json"],
        )
        .unwrap();
    assert_exit_success(&arch, "wf2 archive").unwrap();

    let sync = env
        .run_cli(Some(&mocks), &["quizzes", "sync", "--json"])
        .unwrap();
    assert_exit_success(&sync, "wf2 sync").unwrap();

    // 5. Re-run discovery: completed quiz must no longer appear pending
    let list2 = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let lj2 = parse_json_stdout(&list2, "wf2 post-submit list").unwrap();
    assert!(
        !serde_json::to_string(&lj2)
            .unwrap()
            .contains("quiz-not-started"),
        "Submitted quiz should disappear from pending quizzes list"
    );
}

#[tokio::test]
async fn t4_wf3_coding_assignment_full_lifecycle() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();

    assert_exit_success(
        &env.run_cli(Some(&mocks), &["setup", DEFAULT_TOKEN]).unwrap(),
        "wf3 setup",
    )
    .unwrap();

    let list = env
        .run_cli(Some(&mocks), &["assignments", "list", "--json"])
        .unwrap();
    let lj = parse_json_stdout(&list, "wf3 list").unwrap();
    assert!(serde_json::to_string(&lj).unwrap().contains("Sum of Primes"));

    let scope = env
        .run_cli(Some(&mocks), &["assignments", "scope", "--json"])
        .unwrap();
    assert_exit_success(&scope, "wf3 scope").unwrap();

    let style = env
        .run_cli(Some(&mocks), &["assignments", "style", "--json"])
        .unwrap();
    assert_exit_success(&style, "wf3 style").unwrap();

    let show = env
        .run_cli(
            Some(&mocks),
            &["assignments", "show", "assign_01", "q_01", "--json"],
        )
        .unwrap();
    let shj = parse_json_stdout(&show, "wf3 show").unwrap();
    assert!(serde_json::to_string(&shj).unwrap().contains("pg_01"));

    let sol = env
        .write_workdir_file("solution.py", "print(17)\n")
        .unwrap();
    let sol_s = sol.to_str().unwrap();

    let run = env
        .run_cli(
            Some(&mocks),
            &[
                "assignments",
                "run",
                "assign_01",
                "q_01",
                "--file",
                sol_s,
                "--lang",
                "71",
                "--stdin",
                "7\n",
                "--json",
            ],
        )
        .unwrap();
    assert_exit_success(&run, "wf3 Judge0 run").unwrap();

    let submit = env
        .run_cli(
            Some(&mocks),
            &[
                "assignments",
                "submit",
                "assign_01",
                "q_01",
                "--file",
                sol_s,
                "--lang",
                "71",
                "--json",
            ],
        )
        .unwrap();
    let subj = parse_json_stdout(&submit, "wf3 submit").unwrap();
    assert_eq!(
        get_bool(&subj, &["all_test_cases_passing", "allTestCasesPassing"]),
        Some(true)
    );
}

#[tokio::test]
async fn t4_wf4_interactive_tui_all_five_tabs_pty() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // Launch `newnewton` with no subcommand in interactive PTY
    let mut pty = env.spawn_pty(Some(&mocks), &[], 40, 120).unwrap();
    pty.wait_for_text("Mess", Duration::from_secs(5)).unwrap();

    // Cycle all 5 tabs
    pty.write_all(b"1").unwrap();
    pty.wait_for_text("Breakfast", Duration::from_secs(5)).unwrap();

    pty.write_all(b"2").unwrap();
    pty.wait_for_text("PSP", Duration::from_secs(5)).unwrap();

    pty.write_all(b"3").unwrap();
    pty.wait_for_text("PSP Quiz 1", Duration::from_secs(5)).unwrap();

    pty.write_all(b"4").unwrap();
    pty.wait_for_text("Sum of Primes", Duration::from_secs(5)).unwrap();

    pty.write_all(b"5").unwrap();
    pty.wait_for_text("student_e2e", Duration::from_secs(5)).unwrap();

    // Open and close Help modal
    pty.write_all(b"?").unwrap();
    pty.wait_for_text("Quit", Duration::from_secs(5)).unwrap();
    pty.write_all(b"\x1b").unwrap();
    std::thread::sleep(Duration::from_millis(120));

    // Quit cleanly
    pty.write_all(b"q").unwrap();
    let st = pty.wait_for_exit(Duration::from_secs(5)).unwrap();
    assert!(st.success());
    assert!(pty.has_alt_screen_enter());
    assert!(pty.has_alt_screen_exit());
    assert!(pty.has_cursor_show());
}

#[tokio::test]
async fn t4_wf5_mcp_and_cli_coexistence_with_offline_resilience() {
    let mocks = MockServers::start().await.unwrap();
    let env = TestEnv::new().unwrap();
    env.write_auth_key(DEFAULT_TOKEN).unwrap();

    // Populate Mess cache online
    let mess_online = env
        .run_cli(Some(&mocks), &["mess", "--day", "monday", "--json"])
        .unwrap();
    assert_exit_success(&mess_online, "wf5 populate mess cache").unwrap();

    // Run piped MCP session querying profile, quizzes, assignments
    let mut mcp = env.spawn_mcp(Some(&mocks), &[], &[]).unwrap();
    let _ = mcp.initialize_default().unwrap();

    let u = mcp.call_tool(2, "get_user_info", json!({})).unwrap();
    let (eu, pu) = extract_mcp_tool_json(&u).unwrap();
    assert!(!eu && pu["username"] == "student_e2e");

    let pq = mcp.call_tool(3, "get_pending_quizzes", json!({})).unwrap();
    let (epq, _) = extract_mcp_tool_json(&pq).unwrap();
    assert!(!epq);

    let pa = mcp
        .call_tool(4, "get_pending_assignments", json!({}))
        .unwrap();
    let (epa, _) = extract_mcp_tool_json(&pa).unwrap();
    assert!(!epa);

    // Offline resilience: NEWTON_MESS_URL unreachable -> cached menu still served cleanly
    let mess_offline = env
        .run_cli_with_env(
            Some(&mocks),
            &["mess", "--day", "monday", "--json"],
            &[("NEWTON_MESS_URL", "http://127.0.0.1:1")],
        )
        .unwrap();
    let mj = parse_json_stdout(&mess_offline, "wf5 offline mess cache").unwrap();
    assert!(serde_json::to_string(&mj).unwrap().contains("Kanda Poha"));
}

#[tokio::test]
async fn t4_wf6_token_expiry_recovery_workflow() {
    let mocks = MockServers::start().await.unwrap();
    {
        mocks.state.lms.lock().unwrap().accepted_tokens = Some(vec!["tok_fresh_2026".to_string()]);
    }

    let env = TestEnv::new().unwrap();
    env.write_auth_key("tok_expired_old").unwrap();

    // 1. Expired token fails cleanly
    let expired_att = env
        .run_cli(Some(&mocks), &["attendance"])
        .unwrap();
    assert_exit_failure(&expired_att, "wf6 expired attendance").unwrap();

    // 2. Recover via setup with new token
    let setup = env
        .run_cli(Some(&mocks), &["setup", "tok_fresh_2026"])
        .unwrap();
    assert_exit_success(&setup, "wf6 setup new token").unwrap();

    // 3. Attendance & Quizzes immediately succeed
    let att_ok = env
        .run_cli(Some(&mocks), &["attendance", "--json"])
        .unwrap();
    let aj = parse_json_stdout(&att_ok, "wf6 recovered attendance").unwrap();
    assert!(serde_json::to_string(&aj).unwrap().contains("PSP"));

    let qz_ok = env
        .run_cli(Some(&mocks), &["quizzes", "list", "--json"])
        .unwrap();
    let qj = parse_json_stdout(&qz_ok, "wf6 recovered quizzes").unwrap();
    assert!(serde_json::to_string(&qj)
        .unwrap()
        .contains("quiz-not-started"));

    let _ = stdout_str(&att_ok);
}
