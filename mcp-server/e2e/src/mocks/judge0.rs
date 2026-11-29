use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode, Uri},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
use std::sync::{Arc, Mutex};

use super::state::{Judge0Job, Judge0State, RecordedRequest};

pub fn router(state: Arc<Mutex<Judge0State>>) -> Router {
    Router::new()
        .route("/submissions/", post(create_submission))
        .route("/submissions", post(create_submission))
        .route("/submissions/{token}/", get(poll_submission))
        .route("/submissions/{token}", get(poll_submission))
        .with_state(state)
}

async fn create_submission(
    State(state): State<Arc<Mutex<Judge0State>>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let raw = String::from_utf8_lossy(&body).to_string();
    let mut st = state.lock().unwrap();
    st.requests
        .push(RecordedRequest::from_parts(method.as_str(), &uri, &headers, raw));

    if st.create_status != 200 && st.create_status != 201 {
        return (
            StatusCode::from_u16(st.create_status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"error": "Judge0 creation failed"})),
        )
            .into_response();
    }

    let token = format!("tok_{}", st.next_id);
    st.next_id += 1;
    let job = Judge0Job {
        token: token.clone(),
        poll_count: 0,
        status_sequence: st.default_status_sequence.clone(),
        stdout_b64: st.default_stdout.clone(),
        stderr_b64: st.default_stderr.clone(),
        compile_output_b64: st.default_compile_output.clone(),
        message: None,
    };
    st.jobs.insert(token.clone(), job);

    (
        StatusCode::from_u16(st.create_status).unwrap_or(StatusCode::CREATED),
        Json(json!({ "token": token })),
    )
        .into_response()
}

async fn poll_submission(
    State(state): State<Arc<Mutex<Judge0State>>>,
    Path(token): Path<String>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    st.requests.push(RecordedRequest::from_parts(
        method.as_str(),
        &uri,
        &headers,
        String::new(),
    ));

    let Some(job) = st.jobs.get_mut(&token) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"error": format!("Token {} not found", token)})),
        )
            .into_response();
    };

    let idx = job.poll_count.min(job.status_sequence.len().saturating_sub(1));
    let status_id = *job.status_sequence.get(idx).unwrap_or(&3);
    job.poll_count += 1;

    let desc = match status_id {
        1 => "In Queue",
        2 => "Processing",
        3 => "Accepted",
        4 => "Wrong Answer",
        5 => "Time Limit Exceeded",
        6 => "Compilation Error",
        _ => "Runtime Error",
    };

    let is_terminal = status_id != 1 && status_id != 2;
    (
        StatusCode::OK,
        Json(json!({
            "token": job.token,
            "stdout": if is_terminal { job.stdout_b64.clone() } else { None },
            "stderr": if is_terminal { job.stderr_b64.clone() } else { None },
            "compile_output": if is_terminal { job.compile_output_b64.clone() } else { None },
            "message": if is_terminal { job.message.clone() } else { None },
            "time": if is_terminal { Some("0.015") } else { None },
            "memory": if is_terminal { Some(9420) } else { None },
            "status": {
                "id": status_id,
                "description": desc
            }
        })),
    )
        .into_response()
}
