use axum::{
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri},
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use serde_json::json;
use std::sync::{Arc, Mutex};

use super::state::{GithubState, RecordedRequest};

pub fn router(state: Arc<Mutex<GithubState>>) -> Router {
    Router::new()
        .route("/", get(get_releases))
        .route("/repos/suwupnil/newton-enhancer/releases", get(get_releases))
        .route("/repos/suwupnil/newton-enhancer/releases/latest", get(get_releases))
        .with_state(state)
}

async fn get_releases(
    State(state): State<Arc<Mutex<GithubState>>>,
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

    if st.status != 200 {
        return (
            StatusCode::from_u16(st.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({"message": "GitHub API rate limit or error"})),
        )
            .into_response();
    }

    (StatusCode::OK, Json(st.releases.clone())).into_response()
}
