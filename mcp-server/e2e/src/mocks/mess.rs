use axum::{
    extract::State,
    http::{header, HeaderMap, Method, StatusCode, Uri},
    response::IntoResponse,
    routing::get,
    Router,
};
use std::sync::{Arc, Mutex};

use super::state::{MessState, RecordedRequest};

pub fn router(state: Arc<Mutex<MessState>>) -> Router {
    Router::new()
        .route("/", get(get_root))
        .route("/{*rest}", get(get_chunk))
        .with_state(state)
}

async fn get_root(
    State(state): State<Arc<Mutex<MessState>>>,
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
            [(header::CONTENT_TYPE, "text/plain")],
            format!("Mess error {}", st.status),
        )
            .into_response();
    }

    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        st.html.clone(),
    )
        .into_response()
}

async fn get_chunk(
    State(state): State<Arc<Mutex<MessState>>>,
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
            [(header::CONTENT_TYPE, "text/plain")],
            format!("Mess chunk error {}", st.status),
        )
            .into_response();
    }

    if uri.path() == st.chunk_path {
        (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
            st.chunk_js.clone(),
        )
            .into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "text/plain")],
            format!("Chunk not found: {}", uri.path()),
        )
            .into_response()
    }
}
