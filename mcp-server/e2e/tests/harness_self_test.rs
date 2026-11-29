use newnewton_e2e::env::TestEnv;
use newnewton_e2e::fixtures;
use newnewton_e2e::mocks::MockServers;
use newnewton_e2e::pty::{strip_ansi, PtySession};
use serde_json::{json, Value};
use std::process::Command;
use std::time::Duration;

#[tokio::test]
async fn self_test_mock_servers_lms_judge0_jev_github() {
    let mocks = MockServers::start().await.expect("start mock servers");
    let client = reqwest::Client::new();

    // 1. LMS unauthorized without Bearer token
    let unauth = client
        .get(format!("{}/api/v1/user/me/", mocks.lms_url()))
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status().as_u16(), 401);

    // 2. LMS authorized profile
    let me: Value = client
        .get(format!("{}/api/v1/user/me/", mocks.lms_url()))
        .bearer_auth("tok_test")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(me["username"], "student_e2e");

    // 3. LMS submission state machine: initial -> PATCH -> poll 1 (status 1) -> poll 2 (status 3)
    let init_sub: Value = client
        .get(format!(
            "{}/api/v1/playground/coding/h/pg_01/latest_submission/?username=student_e2e",
            mocks.lms_url()
        ))
        .bearer_auth("tok_test")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(init_sub["hash"], "sub_prev");

    let patch_resp = client
        .patch(format!(
            "{}/api/v1/playground/coding/h/pg_01/?run_hidden_test_cases=true",
            mocks.lms_url()
        ))
        .bearer_auth("tok_test")
        .json(&json!({"hash": "pg_01"}))
        .send()
        .await
        .unwrap();
    assert_eq!(patch_resp.status().as_u16(), 200);

    let poll1: Value = client
        .get(format!(
            "{}/api/v1/playground/coding/h/pg_01/latest_submission/?username=student_e2e",
            mocks.lms_url()
        ))
        .bearer_auth("tok_test")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(poll1["hash"], "sub_new_1");
    assert_eq!(poll1["current_status"], 1);

    let poll2: Value = client
        .get(format!(
            "{}/api/v1/playground/coding/h/pg_01/latest_submission/?username=student_e2e",
            mocks.lms_url()
        ))
        .bearer_auth("tok_test")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(poll2["hash"], "sub_new_1");
    assert_eq!(poll2["current_status"], 3);
    assert_eq!(poll2["submission_test_case_mappings"].as_array().unwrap().len(), 2);

    // 4. Judge0 POST -> poll 1 (status 1) -> poll 2 (status 3)
    let created: Value = client
        .post(format!(
            "{}/submissions/?base64_encoded=true&wait=false",
            mocks.judge0_url()
        ))
        .json(&json!({"language_id": 71, "source_code": "cHJpbnQoMSk=", "stdin": ""}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let tok = created["token"].as_str().unwrap();

    let j1: Value = client
        .get(format!(
            "{}/submissions/{}/?base64_encoded=true&wait=false",
            mocks.judge0_url(),
            tok
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(j1["status"]["id"], 1);

    let j2: Value = client
        .get(format!(
            "{}/submissions/{}/?base64_encoded=true&wait=false",
            mocks.judge0_url(),
            tok
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(j2["status"]["id"], 3);
    assert_eq!(j2["stdout"], "MTcK");

    // 5. Jev & GitHub
    let jev: Value = client
        .post(mocks.jev_url())
        .json(&json!({"model": "jev-latest"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(jev["choice"], "C++ (GCC 9.2.0)");

    let gh: Value = client
        .get(mocks.github_releases_url())
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(gh[0]["tag_name"], "v1.5.0");

    assert!(mocks.lms_requests().len() >= 6);
    assert_eq!(mocks.judge0_requests().len(), 3);
    assert_eq!(mocks.jev_requests().len(), 1);
    assert_eq!(mocks.github_requests().len(), 1);
}

#[tokio::test]
async fn self_test_mock_mess_and_supabase_rest_and_edge() {
    let mocks = MockServers::start().await.expect("start mock servers");
    let client = reqwest::Client::new();

    // Mess HTML + chunk JS
    let html = client
        .get(mocks.mess_url())
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(html.contains(fixtures::DEFAULT_CHUNK_PATH));

    let js = client
        .get(format!("{}{}", mocks.mess_url(), fixtures::DEFAULT_CHUNK_PATH))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(js.contains("j={Monday:{breakfast:["));
    assert_eq!(mocks.mess_requests().len(), 2);

    // Supabase REST eq filter
    let rows: Value = client
        .get(format!(
            "{}/rest/v1/quizzes?assessment_hash=eq.quiz-not-started&select=*",
            mocks.supabase_url()
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["has_answers_revealed"], true);

    let miss: Value = client
        .get(format!(
            "{}/rest/v1/quizzes?assessment_hash=eq.does-not-exist&select=*",
            mocks.supabase_url()
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(miss.as_array().unwrap().len(), 0);

    // Supabase Edge Function ARCHIVE_ONE & SYNC_ALL
    let arch: Value = client
        .post(mocks.supabase_edge_url())
        .json(&json!({"action": "ARCHIVE_ONE", "assessmentHash": "quiz-not-started"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(arch["status"], "SUCCESS");

    let sync: Value = client
        .post(mocks.supabase_edge_url())
        .json(&json!({"action": "SYNC_ALL"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(sync["summary"]["newlyArchived"], 2);
    assert_eq!(mocks.supabase_rest_requests().len(), 2);
    assert_eq!(mocks.supabase_edge_requests().len(), 2);
}

#[test]
fn self_test_test_env_isolation_and_drop_cleanup() {
    let root_path;
    {
        let env = TestEnv::new_without_binary().expect("create temp env");
        root_path = env.root_dir().to_path_buf();
        assert!(env.home_dir().exists());
        assert!(env.config_dir().exists());
        assert!(env.xdg_dir().exists());
        assert!(env.workdir().exists());

        env.write_auth_key("tok_isolated").unwrap();
        assert_eq!(env.read_auth_key().unwrap(), "tok_isolated");

        env.write_cache_file("menu.json", &json!({"ok": true})).unwrap();
        assert!(env.cache_file_exists("menu.json"));

        // Verify configure_command strips ambient vars and isolates HOME/NEWTON_CONFIG_DIR
        let mut cmd = Command::new("/usr/bin/env");
        cmd.env("NEWTON_AUTH_TOKEN", "should_be_stripped");
        cmd.env("SUPABASE_URL", "should_be_stripped");
        env.configure_command(&mut cmd, None);
        let out = cmd.output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains(&format!("HOME={}", env.home_dir().display())));
        assert!(stdout.contains(&format!("NEWTON_CONFIG_DIR={}", env.config_dir().display())));
        assert!(!stdout.contains("should_be_stripped"));
    }
    assert!(
        !root_path.exists(),
        "TempDir {} should be removed on Drop",
        root_path.display()
    );
}

#[test]
fn self_test_pty_spawn_winsize_resize_and_io() {
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c").arg("stty size; sleep 0.3; stty size");
    let mut pty = PtySession::spawn(cmd, 30, 100).expect("spawn PTY");
    let out1 = pty
        .wait_for_text("30 100", Duration::from_secs(3))
        .expect("initial winsize");
    assert!(out1.contains("30 100"));

    pty.resize(45, 140).expect("resize PTY");
    let out2 = pty
        .wait_for_text("45 140", Duration::from_secs(3))
        .expect("resized winsize");
    assert!(out2.contains("45 140"));

    let status = pty.wait_for_exit(Duration::from_secs(3)).expect("exit");
    assert!(status.success());
}

#[test]
fn self_test_ansi_stripper_and_alt_screen_detectors() {
    let sample = "\x1b[?1049h\x1b]0;newNewton\x07\x1b[38;2;255;100;0mMess Menu\x1b[0m\r\n\x1b[12;5HReady\x1b[?25h\x1b[?1049l";
    let clean = strip_ansi(sample);
    assert_eq!(clean, "Mess Menu\nReady");

    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg("printf '\\033[?1049h\\033[32mHello TUI\\033[0m\\033[?25h\\033[?1049l'");
    let mut pty = PtySession::spawn(cmd, 24, 80).expect("spawn PTY");
    let text = pty
        .wait_for_text("Hello TUI", Duration::from_secs(3))
        .expect("wait text");
    let status = pty.wait_for_exit(Duration::from_secs(3)).expect("exit");
    assert!(status.success());
    assert!(text.contains("Hello TUI"));
    assert!(pty.has_alt_screen_enter());
    assert!(pty.has_alt_screen_exit());
    assert!(pty.has_cursor_show());
}

#[test]
fn self_test_fixture_json_validity() {
    assert_eq!(fixtures::default_user_profile()["username"], "student_e2e");
    assert_eq!(
        fixtures::default_applied_courses()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        fixtures::default_learning_courses_sem2()
            .as_array()
            .unwrap()
            .len(),
        5
    );
    assert_eq!(
        fixtures::default_assignments()["results"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        fixtures::default_assessments_sem2()["results"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        fixtures::default_quiz_questions_4tier()["questions"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        fixtures::default_supabase_quizzes()[0]["questions"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert!(fixtures::default_mess_html().contains(fixtures::DEFAULT_CHUNK_PATH));
    assert!(fixtures::default_mess_chunk_js().contains("Monday:{breakfast:["));
    assert_eq!(fixtures::default_github_releases()[0]["tag_name"], "v1.5.0");
}
