use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, Method, StatusCode, Uri},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::state::{RecordedRequest, SupabaseState};

pub fn rest_router(state: Arc<Mutex<SupabaseState>>) -> Router {
    Router::new()
        .route("/rest/v1/quizzes", get(get_quizzes))
        .route("/rest/v1/quizzes/", get(get_quizzes))
        .with_state(state)
}

pub fn edge_router(state: Arc<Mutex<SupabaseState>>) -> Router {
    Router::new()
        .route("/", post(post_edge))
        .route("/functions/v1/sync-quizzes", post(post_edge))
        .route("/functions/v1/sync-quizzes/", post(post_edge))
        .with_state(state)
}

async fn get_quizzes(
    State(state): State<Arc<Mutex<SupabaseState>>>,
    Query(query): Query<HashMap<String, String>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> impl IntoResponse {
    let mut st = state.lock().unwrap();
    st.rest_requests.push(RecordedRequest::from_parts(
        method.as_str(),
        &uri,
        &headers,
        String::new(),
    ));

    if st.rest_status != 200 {
        return (
            StatusCode::from_u16(st.rest_status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"message": "Supabase REST error"})),
        )
            .into_response();
    }

    let mut filtered = st.quizzes.clone();
    if let Some(filter) = query.get("assessment_hash") {
        if let Some(eq_hash) = filter.strip_prefix("eq.") {
            filtered.retain(|q| {
                q.get("assessment_hash").and_then(|v| v.as_str()) == Some(eq_hash)
            });
        } else if let Some(inner) = filter.strip_prefix("in.(").and_then(|s| s.strip_suffix(')')) {
            let hashes: Vec<&str> = inner.split(',').map(|s| s.trim()).collect();
            filtered.retain(|q| {
                q.get("assessment_hash")
                    .and_then(|v| v.as_str())
                    .map(|h| hashes.contains(&h))
                    .unwrap_or(false)
            });
        }
    }

    (StatusCode::OK, Json(Value::Array(filtered))).into_response()
}

async fn post_edge(
    State(state): State<Arc<Mutex<SupabaseState>>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let raw = String::from_utf8_lossy(&body).to_string();
    let mut st = state.lock().unwrap();
    st.edge_requests
        .push(RecordedRequest::from_parts(method.as_str(), &uri, &headers, raw.clone()));

    if st.edge_status != 200 {
        return (
            StatusCode::from_u16(st.edge_status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"status": "ERROR", "message": "Edge function failed"})),
        )
            .into_response();
    }

    let action = serde_json::from_str::<Value>(&raw)
        .ok()
        .and_then(|v| v.get("action").and_then(|a| a.as_str()).map(|s| s.to_string()))
        .unwrap_or_default();

    let resp = match action.as_str() {
        "SYNC_ALL" => st.edge_sync_response.clone(),
        _ => st.edge_archive_response.clone(),
    };
    (StatusCode::OK, Json(resp)).into_response()
}
