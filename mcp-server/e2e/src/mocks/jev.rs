use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::IntoResponse,
    routing::post,
    Json, Router,
};
use serde_json::json;
use std::sync::{Arc, Mutex};

use super::state::{JevState, RecordedRequest};

pub fn router(state: Arc<Mutex<JevState>>) -> Router {
    Router::new()
        .route("/", post(handle_jev))
        .route("/v1/systemone", post(handle_jev))
        .route("/v1/systemone/", post(handle_jev))
        .with_state(state)
}

async fn handle_jev(
    State(state): State<Arc<Mutex<JevState>>>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let raw = String::from_utf8_lossy(&body).to_string();
    let mut st = state.lock().unwrap();
    st.requests
        .push(RecordedRequest::from_parts(method.as_str(), &uri, &headers, raw));

    if st.status != 200 {
        return (
            StatusCode::from_u16(st.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"error": "Mock Jev error"})),
        )
            .into_response();
    }

    (StatusCode::OK, Json(st.response.clone())).into_response()
}
