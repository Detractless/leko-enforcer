use std::collections::HashMap;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, options, post};
use axum::Router;
use serde_json::{json, Value};

use crate::evaluate::{DaemonService, EvaluateRequest};
use crate::policy::{build_v2_policy, format_block_speech, HandoffDebouncer};
use crate::site_routes::usage_site::countdown::time_left::time_left_json;

pub struct AppState {
    pub port: u16,
    pub settings_path: PathBuf,
    pub handoff_path: PathBuf,
    pub handoff: HandoffDebouncer,
    pub service: DaemonService,
}

fn cors_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("content-type, x-wae-bridge"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    headers
}

fn json_resp(status: StatusCode, body: Value) -> Response {
    let mut resp = (status, axum::Json(body)).into_response();
    resp.headers_mut().extend(cors_headers());
    resp
}

async fn handle_options() -> Response {
    let mut resp = StatusCode::NO_CONTENT.into_response();
    resp.headers_mut().extend(cors_headers());
    resp
}

async fn health(State(st): State<Arc<AppState>>) -> Response {
    json_resp(
        StatusCode::OK,
        json!({ "status": "ok", "service": "wae-daemon", "port": st.port }),
    )
}

async fn get_policy(State(st): State<Arc<AppState>>) -> Response {
    let pol = build_v2_policy(&st.settings_path);
    json_resp(StatusCode::OK, pol.to_json())
}

async fn get_policy_version(State(st): State<Arc<AppState>>) -> Response {
    let pol = build_v2_policy(&st.settings_path);
    json_resp(StatusCode::OK, json!({ "version": pol.version }))
}

async fn policy_events(
    State(st): State<Arc<AppState>>,
) -> Response {
    let stream = async_stream(st);
    let mut resp = Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response();
    resp.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    resp.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    resp
}

fn async_stream(
    st: Arc<AppState>,
) -> impl tokio_stream::Stream<Item = Result<Event, Infallible>> {
    let (tx, rx) = tokio::sync::mpsc::channel(16);
    tokio::spawn(async move {
        let mut last = build_v2_policy(&st.settings_path).version;
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let current = build_v2_policy(&st.settings_path).version;
            if current != last {
                last = current.clone();
                if tx.send(Ok(Event::default().event("version").data(current))).await.is_err() {
                    break;
                }
            }
        }
    });
    tokio_stream::wrappers::ReceiverStream::new(rx)
}

async fn get_history(State(st): State<Arc<AppState>>) -> Response {
    let history = st.service.read_history(50);
    json_resp(
        StatusCode::OK,
        json!({ "count": history.len(), "history": history }),
    )
}

/// The last web page judged, from memory: `{"domain": ..., "seen_at": unix_ms}`.
async fn get_active_site(State(st): State<Arc<AppState>>) -> Response {
    json_resp(StatusCode::OK, st.service.active_site.to_json())
}

/// Seconds left today on a time-limited site: `?domain=netflix.com`.
async fn get_time_left(State(st): State<Arc<AppState>>, Query(query): Query<HashMap<String, String>>) -> Response {
    let domain = query.get("domain").map(String::as_str).unwrap_or("");
    json_resp(StatusCode::OK, time_left_json(&st.settings_path, domain))
}

async fn bridge_next()-> Response {
    let mut resp = StatusCode::NO_CONTENT.into_response();
    resp.headers_mut().extend(cors_headers());
    resp
}

async fn post_evaluate(State(st): State<Arc<AppState>>, body: Bytes) -> Response {
    let Ok(req) = serde_json::from_slice::<EvaluateRequest>(&body) else {
        return json_resp(StatusCode::BAD_REQUEST, json!({ "error": "invalid_json" }));
    };
    let is_test = req.is_test;
    let url = req.url.clone();
    let rec = st.service.evaluate_page(req).await;
    if rec.verdict == "BLOCK" && !is_test {
        let reason = rec.policy_triggered.as_deref().unwrap_or("blocked");
        let speech = format_block_speech(&url, reason, None, None);
        st.handoff.emit(&st.handoff_path, &url, reason, &speech);
    }
    json_resp(StatusCode::OK, rec.to_json())
}

async fn post_block_handoff(State(st): State<Arc<AppState>>, body: Bytes) -> Response {
    let Ok(val) = serde_json::from_slice::<Value>(&body) else {
        return json_resp(StatusCode::BAD_REQUEST, json!({ "error": "invalid_json" }));
    };
    let domain = val
        .get("domain")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if domain.is_empty() {
        return json_resp(StatusCode::BAD_REQUEST, json!({ "error": "domain_required" }));
    }
    let pol = build_v2_policy(&st.settings_path);
    let rule_meta = pol.blocked_meta(&domain);
    let reason = val
        .get("reason")
        .and_then(Value::as_str)
        .unwrap_or("blocked");
    let pass_status = val.get("pass_status").and_then(Value::as_str);
    let speech = format_block_speech(&domain, reason, rule_meta.as_ref(), pass_status);
    let emitted = st.handoff.emit(&st.handoff_path, &domain, reason, &speech);
    let id = emitted.as_ref().and_then(|v| v.get("id").cloned()).unwrap_or(Value::Null);
    json_resp(StatusCode::OK, json!({ "ok": emitted.is_some(), "id": id }))
}

async fn post_evaluate_chunks(State(st): State<Arc<AppState>>, body: Bytes) -> Response {
    let Ok(val) = serde_json::from_slice::<Value>(&body) else {
        return json_resp(StatusCode::BAD_REQUEST, json!({ "error": "invalid_json" }));
    };
    let chunks = val
        .get("chunks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let total = val
        .get("total_extracted")
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(chunks.len());
    json_resp(StatusCode::OK, st.service.evaluate_chunks(&chunks, total))
}

async fn bridge_hello() -> Response {
    json_resp(
        StatusCode::OK,
        json!({ "ok": true, "bridge": 3, "service": "wae-stage0" }),
    )
}

async fn bridge_result() -> Response {
    json_resp(StatusCode::OK, json!({ "ok": true }))
}

async fn not_found(method: Method, uri: axum::http::Uri) -> Response {
    let _ = method;
    json_resp(
        StatusCode::NOT_FOUND,
        json!({ "error": "not_found", "path": uri.path() }),
    )
}

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/health", get(health).options(handle_options))
        .route("/api/status", get(health).options(handle_options))
        .route("/api/policy", get(get_policy).options(handle_options))
        .route("/api/policy-version", get(get_policy_version).options(handle_options))
        .route("/api/policy-events", get(policy_events).options(handle_options))
        .route("/api/rules-version", get(get_policy_version).options(handle_options))
        .route("/api/rules-events", get(policy_events).options(handle_options))
        .route("/api/history", get(get_history).options(handle_options))
        .route("/api/active-site", get(get_active_site).options(handle_options))
        .route("/api/time-left", get(get_time_left).options(handle_options))
        .route("/bridge/next", get(bridge_next).options(handle_options))
        .route("/api/evaluate", post(post_evaluate).options(handle_options))
        .route("/api/block-handoff", post(post_block_handoff).options(handle_options))
        .route("/api/rule-handoff", post(post_block_handoff).options(handle_options))
        .route("/api/evaluate-chunks", post(post_evaluate_chunks).options(handle_options))
        .route("/bridge/hello", post(bridge_hello).options(handle_options))
        .route("/bridge/result", post(bridge_result).options(handle_options))
        .route("/{*path}", options(handle_options))
        .fallback(not_found)
        .with_state(state)
}
