use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, Method, StatusCode, Uri},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::state::{LmsState, RecordedRequest, SubmissionMachine};

pub fn router(state: Arc<Mutex<LmsState>>) -> Router {
    Router::new()
        .route("/api/v1/user/me/", get(get_user_me))
        .route("/api/v1/user/me", get(get_user_me))
        .route("/api/v2/course/all/applied/", get(get_applied_courses))
        .route("/api/v2/course/all/applied", get(get_applied_courses))
        .route("/api/v1/course/h/{c}/details/", get(get_course_details))
        .route(
            "/api/v1/course/h/{c}/course_redirection_details/",
            get(get_course_redirection),
        )
        .route(
            "/api/v2/course/h/{c}/learning_course/all/",
            get(get_learning_courses),
        )
        .route(
            "/api/v2/course/h/{c}/self_performance/",
            get(get_self_performance),
        )
        .route("/api/v2/course/h/{c}/lecture/all/", get(get_lectures))
        .route("/api/v2/course/h/{c}/assignment/all/", get(get_assignments))
        .route(
            "/api/v1/course/h/{c}/assignment/h/{a}/question/h/{q}/details/",
            get(get_question_details),
        )
        .route(
            "/api/v1/playground/coding/h/{pg}/",
            get(get_playground).patch(patch_playground),
        )
        .route(
            "/api/v1/playground/coding/h/{pg}/submission/",
            get(get_playground),
        )
        .route(
            "/api/v1/playground/coding/h/{pg}/latest_submission/",
            get(get_latest_submission),
        )
        .route(
            "/api/v2/course/h/{c}/assessment/all/",
            get(get_assessments),
        )
        .route(
            "/api/v1/course/h/{c}/assessment/h/{a}/instructions/",
            get(get_assessment_instructions),
        )
        .route(
            "/api/v1/integrated_assessments/{c}/h/{a}/honor_code/",
            post(post_honor_code),
        )
        .route(
            "/api/v1/integrated_assessments/h/{c}/h/{a}/honor_code/",
            post(post_honor_code),
        )
        .route(
            "/api/v1/course/h/{c}/assessment/h/{a}/questions/",
            get(get_quiz_questions).post(post_quiz_finalize),
        )
        .route(
            "/api/v1/course/h/{c}/assessment/h/{a}/question/",
            post(post_quiz_question),
        )
        .with_state(state)
}

fn record_and_check(
    st: &mut LmsState,
    method: &Method,
    uri: &Uri,
    headers: &HeaderMap,
    raw_body: String,
) -> Result<(), (StatusCode, Json<Value>)> {
    st.requests
        .push(RecordedRequest::from_parts(method.as_str(), uri, headers, raw_body));

    if let Some(code) = st.force_auth_status {
        return Err((
            StatusCode::from_u16(code).unwrap_or(StatusCode::UNAUTHORIZED),
            Json(json!({"detail": "Authentication credentials were not provided or invalid."})),
        ));
    }

    let auth_header = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let token = auth_header.strip_prefix("Bearer ").unwrap_or("").trim();

    if token.is_empty() || st.rejected_tokens.contains(token) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({"detail": "Invalid token."})),
        ));
    }
    if let Some(ref accepted) = st.accepted_tokens {
        if !accepted.iter().any(|t| t == token) {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(json!({"detail": "Token not accepted."})),
            ));
        }
    }

    let path = uri.path();
    for (needle, &code) in &st.status_overrides {
        if path.contains(needle) {
            return Err((
                StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                Json(json!({"detail": format!("Mock override {} for {}", code, path)})),
            ));
        }
    }

    Ok(())
}

async fn get_user_me(
    State(state): State<Arc<Mutex<LmsState>>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    (StatusCode::OK, Json(st.user_profile.clone())).into_response()
}

async fn get_applied_courses(
    State(state): State<Arc<Mutex<LmsState>>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    (StatusCode::OK, Json(st.applied_courses.clone())).into_response()
}

async fn get_course_details(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path(c): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    (
        StatusCode::OK,
        Json(json!({ "hash": c, "admin_course": { "hash": "sem-2-active", "title": "Semester 2 (Spring 2026)" } })),
    )
        .into_response()
}

async fn get_course_redirection(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path(_c): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    (
        StatusCode::OK,
        Json(json!({ "admin_course": { "hash": "sem-2-active", "title": "Semester 2 (Spring 2026)" } })),
    )
        .into_response()
}

async fn get_learning_courses(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path(c): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    let body = st
        .learning_courses
        .get(&c)
        .cloned()
        .unwrap_or_else(|| json!([]));
    (StatusCode::OK, Json(body)).into_response()
}

async fn get_self_performance(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path(c): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    let body = st
        .self_performance
        .get(&c)
        .cloned()
        .unwrap_or_else(|| json!({ "total_lectures": 0, "total_lectures_attended": 0 }));
    (StatusCode::OK, Json(body)).into_response()
}

async fn get_lectures(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path(c): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    let body = st.lectures.get(&c).cloned().unwrap_or_else(|| json!([]));
    (StatusCode::OK, Json(body)).into_response()
}

async fn get_assignments(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path(_c): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    let mut data = st.assignments.clone();
    if let Some(statuses_str) = query.get("attempt_statuses") {
        let allowed: Vec<i64> = statuses_str
            .split(',')
            .filter_map(|s| s.trim().parse::<i64>().ok())
            .collect();
        if !allowed.is_empty() {
            if let Some(results) = data.get_mut("results").and_then(|v| v.as_array_mut()) {
                for assign in results.iter_mut() {
                    if let Some(qs) = assign
                        .get_mut("assignment_questions")
                        .and_then(|v| v.as_array_mut())
                    {
                        qs.retain(|q| {
                            q.get("attempt_status")
                                .and_then(|s| s.as_i64())
                                .map(|s| allowed.contains(&s))
                                .unwrap_or(true)
                        });
                    }
                }
                results.retain(|a| {
                    a.get("assignment_questions")
                        .and_then(|v| v.as_array())
                        .map(|qs| !qs.is_empty())
                        .unwrap_or(false)
                });
                let count = results.len();
                data["count"] = json!(count);
            }
        }
    }
    (StatusCode::OK, Json(data)).into_response()
}

async fn get_question_details(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path((_c, _a, q)): Path<(String, String, String)>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    if let Some(details) = st.question_details.get(&q) {
        (StatusCode::OK, Json(details.clone())).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(json!({"detail": format!("Question {} not found", q)})),
        )
            .into_response()
    }
}

async fn get_playground(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path(pg): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    if let Some(val) = st.playgrounds.get(&pg) {
        (StatusCode::OK, Json(val.clone())).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(json!({"detail": format!("Playground {} not found", pg)})),
        )
            .into_response()
    }
}

async fn patch_playground(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path(pg): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let raw = String::from_utf8_lossy(&body).to_string();
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, raw) {
        return err.into_response();
    }
    let run_hidden = query
        .get("run_hidden_test_cases")
        .map(|v| v == "true")
        .unwrap_or(false);
    if run_hidden {
        let entry = st
            .submissions
            .entry(pg.clone())
            .or_insert_with(SubmissionMachine::default);
        entry.patch_count += 1;
        entry.poll_count = 0;
        entry.new_hash = format!("sub_new_{}", entry.patch_count);
    }
    (StatusCode::OK, Json(json!({ "status": "saved" }))).into_response()
}

async fn get_latest_submission(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path(pg): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    let machine = st
        .submissions
        .entry(pg)
        .or_insert_with(SubmissionMachine::default);
    if machine.patch_count == 0 {
        return (
            StatusCode::OK,
            Json(json!({
                "hash": machine.initial_hash,
                "wrong_submission": false,
                "number_of_test_cases_passing": 2,
                "current_status": 3,
                "submission_score": 100.0,
                "submission_test_case_mappings": []
            })),
        )
            .into_response();
    }

    machine.poll_count += 1;
    if machine.poll_count == 1 {
        return (
            StatusCode::OK,
            Json(json!({
                "hash": machine.new_hash,
                "wrong_submission": false,
                "number_of_test_cases_passing": 0,
                "current_status": 1,
                "submission_score": null,
                "submission_test_case_mappings": []
            })),
        )
            .into_response();
    }

    let status_text = match machine.final_status {
        3 => "Accepted",
        4 => "Wrong Answer",
        5 => "Time Limit Exceeded",
        6 => "Compilation Error",
        _ => "Failed",
    };

    (
        StatusCode::OK,
        Json(json!({
            "hash": machine.new_hash,
            "wrong_submission": machine.wrong_submission,
            "number_of_test_cases_passing": machine.passing_count,
            "current_status": machine.final_status,
            "submission_score": machine.score,
            "submission_test_case_mappings": [
                {
                    "status": machine.final_status,
                    "status_text": status_text,
                    "time": 0.02,
                    "memory": 10240,
                    "assignment_question_test_case_mapping": {
                        "hash": "tc1",
                        "title": "Sample 1",
                        "input": "7",
                        "output": "17",
                        "hidden": false
                    }
                },
                {
                    "status": machine.final_status,
                    "status_text": status_text,
                    "time": 0.03,
                    "memory": 10500,
                    "assignment_question_test_case_mapping": {
                        "hash": "tc2",
                        "title": "Hidden 1",
                        "input": null,
                        "output": null,
                        "hidden": true
                    }
                }
            ]
        })),
    )
        .into_response()
}

async fn get_assessments(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path(c): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    let mut resp = st
        .assessments
        .get(&c)
        .cloned()
        .unwrap_or_else(|| json!({ "count": 0, "results": [] }));
    if !st.completed_assessments.is_empty() {
        if let Some(arr) = resp.get_mut("results").and_then(|v| v.as_array_mut()) {
            for item in arr.iter_mut() {
                if let Some(h) = item.get("hash").and_then(|v| v.as_str()) {
                    if st.completed_assessments.contains(h) {
                        item["course_user_assessment_mapping"] = json!({
                            "hash": format!("map-done-{}", h),
                            "completed": true,
                            "marks": 100.0,
                            "total_question_count": 4,
                            "attempted_question_count": 4
                        });
                    }
                }
            }
        }
    }
    (StatusCode::OK, Json(resp)).into_response()
}

async fn get_assessment_instructions(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path((_c, a)): Path<(String, String)>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    let body = st.instructions.get(&a).cloned().unwrap_or_else(|| {
        json!({
            "honor_code": false,
            "has_acknowledged_honor_code": true,
            "title": a
        })
    });
    (StatusCode::OK, Json(body)).into_response()
}

async fn post_honor_code(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path((_c, a)): Path<(String, String)>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let raw = String::from_utf8_lossy(&body).to_string();
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, raw) {
        return err.into_response();
    }
    st.honor_code_acks.push(a.clone());
    if let Some(inst) = st.instructions.get_mut(&a) {
        inst["has_acknowledged_honor_code"] = json!(true);
    }
    (StatusCode::OK, Json(json!({ "acknowledged": true }))).into_response()
}

async fn get_quiz_questions(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path((_c, a)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, String::new()) {
        return err.into_response();
    }
    let is_new_attempt = query.get("new_attempt").map(|v| v == "true").unwrap_or(false);
    if is_new_attempt {
        if let Some(&code) = st.new_attempt_status.get(&a) {
            return (
                StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST),
                Json(json!({"detail": "Attempt already started"})),
            )
                .into_response();
        }
    }
    if let Some(qs) = st.quiz_questions.get(&a) {
        (StatusCode::OK, Json(qs.clone())).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(json!({"detail": format!("Assessment {} not found", a)})),
        )
            .into_response()
    }
}

async fn post_quiz_question(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path((_c, a)): Path<(String, String)>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let raw = String::from_utf8_lossy(&body).to_string();
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, raw.clone()) {
        return err.into_response();
    }
    if let Ok(val) = serde_json::from_str::<Value>(&raw) {
        if let Some(q_hash) = val.get("hash").and_then(|v| v.as_str()) {
            if let Some(&code) = st.question_save_status.get(q_hash) {
                return (
                    StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                    Json(json!({"detail": format!("Mock question save error for {}", q_hash)})),
                )
                    .into_response();
            }
            if val.get("value").is_some() {
                let new_val = val.get("value").cloned().unwrap_or(Value::Null);
                if let Some(qs) = st
                    .quiz_questions
                    .get_mut(&a)
                    .and_then(|q| q.get_mut("questions"))
                    .and_then(|v| v.as_array_mut())
                {
                    for item in qs.iter_mut() {
                        if item.get("hash").and_then(|v| v.as_str()) == Some(q_hash) {
                            item["value"] = new_val.clone();
                            item["marked_choice"] = new_val.clone();
                        }
                    }
                }
            }
        }
    }
    (StatusCode::OK, Json(json!({ "status": "ok" }))).into_response()
}

async fn post_quiz_finalize(
    State(state): State<Arc<Mutex<LmsState>>>,
    Path((_c, a)): Path<(String, String)>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let raw = String::from_utf8_lossy(&body).to_string();
    let mut st = state.lock().unwrap();
    if let Err(err) = record_and_check(&mut st, &method, &uri, &headers, raw) {
        return err.into_response();
    }
    if let Some(&code) = st.finalize_status.get(&a) {
        return (
            StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST),
            Json(json!({"detail": "Finalization rejected"})),
        )
            .into_response();
    }
    st.completed_assessments.insert(a);
    (StatusCode::OK, Json(json!({ "completed": true, "marks": 100.0 }))).into_response()
}
