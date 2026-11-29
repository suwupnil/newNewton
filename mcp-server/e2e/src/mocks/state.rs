use axum::http::HeaderMap;
use base64::Engine;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::fixtures;

#[derive(Debug, Clone)]
pub struct RecordedRequest {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: BTreeMap<String, String>,
    pub raw_body: String,
    pub body_json: Option<Value>,
}

impl RecordedRequest {
    pub fn from_parts(method: &str, uri: &axum::http::Uri, headers: &HeaderMap, raw_body: String) -> Self {
        let mut hmap = BTreeMap::new();
        for (k, v) in headers.iter() {
            if let Ok(val) = v.to_str() {
                hmap.insert(k.as_str().to_ascii_lowercase(), val.to_string());
            }
        }
        let body_json = if raw_body.trim().is_empty() {
            None
        } else {
            serde_json::from_str::<Value>(&raw_body).ok()
        };
        Self {
            method: method.to_string(),
            path: uri.path().to_string(),
            query: uri.query().unwrap_or("").to_string(),
            headers: hmap,
            raw_body,
            body_json,
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(&name.to_ascii_lowercase()).map(|s| s.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct SubmissionMachine {
    pub initial_hash: String,
    pub new_hash: String,
    pub patch_count: usize,
    pub poll_count: usize,
    pub final_status: i64,
    pub all_passing: bool,
    pub wrong_submission: bool,
    pub passing_count: usize,
    pub score: f64,
}

impl Default for SubmissionMachine {
    fn default() -> Self {
        Self {
            initial_hash: "sub_prev".to_string(),
            new_hash: "sub_new_1".to_string(),
            patch_count: 0,
            poll_count: 0,
            final_status: 3,
            all_passing: true,
            wrong_submission: false,
            passing_count: 2,
            score: 100.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Judge0Job {
    pub token: String,
    pub poll_count: usize,
    pub status_sequence: Vec<i64>,
    pub stdout_b64: Option<String>,
    pub stderr_b64: Option<String>,
    pub compile_output_b64: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug)]
pub struct LmsState {
    pub user_profile: Value,
    pub accepted_tokens: Option<Vec<String>>,
    pub rejected_tokens: HashSet<String>,
    pub force_auth_status: Option<u16>,
    /// Substring -> HTTP status override
    pub status_overrides: HashMap<String, u16>,
    /// Specific question hash -> HTTP status on POST .../question/
    pub question_save_status: HashMap<String, u16>,
    pub applied_courses: Value,
    pub learning_courses: HashMap<String, Value>,
    pub self_performance: HashMap<String, Value>,
    pub lectures: HashMap<String, Value>,
    pub assignments: Value,
    pub question_details: HashMap<String, Value>,
    pub playgrounds: HashMap<String, Value>,
    pub submissions: HashMap<String, SubmissionMachine>,
    pub assessments: HashMap<String, Value>,
    pub instructions: HashMap<String, Value>,
    pub quiz_questions: HashMap<String, Value>,
    pub new_attempt_status: HashMap<String, u16>,
    pub finalize_status: HashMap<String, u16>,
    pub completed_assessments: HashSet<String>,
    pub honor_code_acks: Vec<String>,
    pub requests: Vec<RecordedRequest>,
}

impl Default for LmsState {
    fn default() -> Self {
        let mut learning_courses = HashMap::new();
        learning_courses.insert("sem-2-active".to_string(), fixtures::default_learning_courses_sem2());
        learning_courses.insert("prog-btech-26".to_string(), fixtures::default_learning_courses_sem2());

        let mut self_performance = HashMap::new();
        // PSP Lecture: 18/21, PSP Lab: 8/9 -> combined 26/30 (86.7%), skips at 0.75 = floor(26/0.75)-30 = 34-30 = 4
        self_performance.insert(
            "lu-psp-lec".to_string(),
            json!({ "total_lectures": 21, "total_lectures_attended": 18 }),
        );
        self_performance.insert(
            "lu-psp-lab".to_string(),
            json!({ "total_lectures": 9, "total_lectures_attended": 8 }),
        );
        // Maths I: 14/20 (70.0%), recover at 0.75 = ceil((15 - 14)/0.25) = 4
        self_performance.insert(
            "lu-maths".to_string(),
            json!({ "total_lectures": 20, "total_lectures_attended": 14 }),
        );
        // S&AI: 13/16 (81.25%)
        self_performance.insert(
            "lu-sai".to_string(),
            json!({ "total_lectures": 16, "total_lectures_attended": 13 }),
        );
        // Robotics Lab: standalone practical 9/10
        self_performance.insert(
            "lu-robo-lab".to_string(),
            json!({ "total_lectures": 10, "total_lectures_attended": 9 }),
        );

        let mut lectures = HashMap::new();
        for unit in ["lu-psp-lec", "lu-psp-lab", "lu-maths", "lu-sai", "lu-robo-lab"] {
            lectures.insert(unit.to_string(), fixtures::default_lectures_for_unit(unit));
        }
        lectures.insert("sem-2-active".to_string(), fixtures::default_lectures_for_unit("lu-psp-lec"));
        lectures.insert("prog-btech-26".to_string(), fixtures::default_lectures_for_unit("lu-psp-lec"));

        let mut question_details = HashMap::new();
        question_details.insert(
            "q_01".to_string(),
            json!({ "hash": "pg_01", "type": "CODING", "sub_type": 1 }),
        );
        question_details.insert(
            "q_02".to_string(),
            json!({ "hash": "pg_02", "type": "CODING", "sub_type": 1 }),
        );

        let mut playgrounds = HashMap::new();
        playgrounds.insert("pg_01".to_string(), fixtures::default_coding_playground("pg_01"));
        playgrounds.insert("pg_02".to_string(), fixtures::default_coding_playground("pg_02"));

        let mut submissions = HashMap::new();
        submissions.insert("pg_01".to_string(), SubmissionMachine::default());
        submissions.insert("pg_02".to_string(), SubmissionMachine::default());

        let mut assessments = HashMap::new();
        assessments.insert("sem-2-active".to_string(), fixtures::default_assessments_sem2());
        assessments.insert("prog-btech-26".to_string(), fixtures::default_assessments_sem2());

        let mut instructions = HashMap::new();
        instructions.insert(
            "quiz-not-started".to_string(),
            json!({
                "honor_code": true,
                "has_acknowledged_honor_code": false,
                "title": "PSP Quiz 1: Loops & Conditionals"
            }),
        );
        instructions.insert(
            "quiz-past-deadline".to_string(),
            json!({
                "honor_code": true,
                "has_acknowledged_honor_code": true,
                "title": "PSP Lab Quiz: Pointers"
            }),
        );

        let mut quiz_questions = HashMap::new();
        quiz_questions.insert("quiz-not-started".to_string(), fixtures::default_quiz_questions_4tier());
        quiz_questions.insert("quiz-past-deadline".to_string(), fixtures::default_quiz_questions_4tier());

        Self {
            user_profile: fixtures::default_user_profile(),
            accepted_tokens: None,
            rejected_tokens: HashSet::new(),
            force_auth_status: None,
            status_overrides: HashMap::new(),
            question_save_status: HashMap::new(),
            applied_courses: fixtures::default_applied_courses(),
            learning_courses,
            self_performance,
            lectures,
            assignments: fixtures::default_assignments(),
            question_details,
            playgrounds,
            submissions,
            assessments,
            instructions,
            quiz_questions,
            new_attempt_status: HashMap::new(),
            finalize_status: HashMap::new(),
            completed_assessments: HashSet::new(),
            honor_code_acks: Vec::new(),
            requests: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct Judge0State {
    pub next_id: usize,
    pub jobs: HashMap<String, Judge0Job>,
    pub default_status_sequence: Vec<i64>,
    pub default_stdout: Option<String>,
    pub default_stderr: Option<String>,
    pub default_compile_output: Option<String>,
    pub create_status: u16,
    pub requests: Vec<RecordedRequest>,
}

impl Default for Judge0State {
    fn default() -> Self {
        Self {
            next_id: 1,
            jobs: HashMap::new(),
            default_status_sequence: vec![1, 3],
            default_stdout: Some(base64::engine::general_purpose::STANDARD.encode("17\n")),
            default_stderr: None,
            default_compile_output: None,
            create_status: 201,
            requests: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct JevState {
    pub status: u16,
    pub response: Value,
    pub requests: Vec<RecordedRequest>,
}

impl Default for JevState {
    fn default() -> Self {
        Self {
            status: 200,
            response: json!({
                "choice": "C++ (GCC 9.2.0)",
                "reasoning": "Tight 10^5 constraint favors C++."
            }),
            requests: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct MessState {
    pub status: u16,
    pub html: String,
    pub chunk_path: String,
    pub chunk_js: String,
    pub requests: Vec<RecordedRequest>,
}

impl Default for MessState {
    fn default() -> Self {
        Self {
            status: 200,
            html: fixtures::default_mess_html(),
            chunk_path: fixtures::DEFAULT_CHUNK_PATH.to_string(),
            chunk_js: fixtures::default_mess_chunk_js(),
            requests: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct SupabaseState {
    pub rest_status: u16,
    pub edge_status: u16,
    pub quizzes: Vec<Value>,
    pub edge_archive_response: Value,
    pub edge_sync_response: Value,
    pub rest_requests: Vec<RecordedRequest>,
    pub edge_requests: Vec<RecordedRequest>,
}

impl Default for SupabaseState {
    fn default() -> Self {
        Self {
            rest_status: 200,
            edge_status: 200,
            quizzes: fixtures::default_supabase_quizzes(),
            edge_archive_response: json!({
                "status": "SUCCESS",
                "assessmentHash": "quiz-not-started",
                "hasAnswersRevealed": true
            }),
            edge_sync_response: json!({
                "status": "SUCCESS",
                "summary": {
                    "totalFound": 5,
                    "alreadyExisted": 3,
                    "newlyArchived": 2
                }
            }),
            rest_requests: Vec::new(),
            edge_requests: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct GithubState {
    pub status: u16,
    pub releases: Value,
    pub requests: Vec<RecordedRequest>,
}

impl Default for GithubState {
    fn default() -> Self {
        Self {
            status: 200,
            releases: fixtures::default_github_releases(),
            requests: Vec::new(),
        }
    }
}

#[derive(Clone, Default)]
pub struct SharedMockState {
    pub lms: Arc<Mutex<LmsState>>,
    pub judge0: Arc<Mutex<Judge0State>>,
    pub jev: Arc<Mutex<JevState>>,
    pub mess: Arc<Mutex<MessState>>,
    pub supabase: Arc<Mutex<SupabaseState>>,
    pub github: Arc<Mutex<GithubState>>,
}
