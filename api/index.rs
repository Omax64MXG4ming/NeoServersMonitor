use once_cell::sync::Lazy;
use reqwest::{Client, Method};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use url::form_urlencoded;
use http::StatusCode;
use vercel_runtime::{
    run,
    service_fn,
    Error,
    Request,
    Response,
    ResponseBody,
};

static VISITORS: Lazy<Mutex<HashMap<String, Visitor>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

#[derive(Debug, Deserialize)]
struct Config {
    servers: Vec<ServerConfig>,
}

#[derive(Debug, Deserialize, Clone)]
struct ServerConfig {
    id: String,
    name: String,
    url: String,
    #[serde(default = "default_method")]
    method: String,
    #[serde(default = "default_status")]
    expected_status: u16,
}

#[derive(Debug, Serialize)]
struct ServerResult {
    id: String,
    name: String,
    url: String,
    status: String,
    http_status: Option<u16>,
    latency_ms: Option<u128>,
    checked_at: u64,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct Visitor {
    visitor_id: String,
    device: String,
    browser: String,
    os: String,
    language: String,
    timezone: String,
    last_seen: u64,
}

fn default_method() -> String { "GET".to_string() }
fn default_status() -> u16 { 200 }

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

fn query_params(req: &Request) -> HashMap<String, String> {
    req.uri().query().map(|q| {
        form_urlencoded::parse(q.as_bytes())
            .into_owned()
            .collect::<HashMap<_, _>>()
    }).unwrap_or_default()
}

fn response(
    status: StatusCode,
    value: Value,
) -> Result<Response<ResponseBody>, Error> {
    Ok(Response::builder()
        .status(status)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("Cache-Control", "no-store")
        .header("Access-Control-Allow-Origin", "*")
        .header("Access-Control-Allow-Methods", "GET, OPTIONS")
        .header("Access-Control-Allow-Headers", "Content-Type")
        .body(ResponseBody::from(value.to_string()))?)
}
async fn check_server(client: &Client, server: ServerConfig) -> ServerResult {
    let checked_at = now();
    let method = if server.method.eq_ignore_ascii_case("HEAD") { Method::HEAD } else { Method::GET };
    let started = std::time::Instant::now();

    let result = client.request(method, &server.url).send().await;
    match result {
        Ok(resp) => {
            let code = resp.status().as_u16();
            let latency = started.elapsed().as_millis();
            let ok = code == server.expected_status;
            ServerResult {
                id: server.id,
                name: server.name,
                url: server.url,
                status: if ok { "ONLINE" } else { "DEGRADED" }.to_string(),
                http_status: Some(code),
                latency_ms: Some(latency),
                checked_at,
                error: if ok { None } else { Some(format!("Se esperaba HTTP {}, se recibió {}", server.expected_status, code)) },
            }
        }
        Err(err) => ServerResult {
            id: server.id,
            name: server.name,
            url: server.url,
            status: "OFFLINE".to_string(),
            http_status: None,
            latency_ms: None,
            checked_at,
            error: Some(if err.is_timeout() { "Tiempo de espera agotado".to_string() } else { "No se pudo conectar al servidor".to_string() }),
        }
    }
}

async fn handler(req: Request) -> Result<Response<ResponseBody>, Error> {
    if req.method() == "OPTIONS" {
        return response(StatusCode::OK, json!({"ok": true}));
    }
    if req.method() != "GET" {
        return response(StatusCode::METHOD_NOT_ALLOWED, json!({"error": "Usá GET"}));
    }

    let params = query_params(&req);
    match params.get("action").map(String::as_str).unwrap_or("status") {
        "status" => {
            let raw = include_str!("../server.json");
            let config: Config = serde_json::from_str(raw)?;
            let client = Client::builder()
                .timeout(Duration::from_secs(4))
                .user_agent("Neo-Server-Monitor/1.0")
                .redirect(reqwest::redirect::Policy::limited(5))
                .build()?;

            let mut checks = Vec::new();
            for server in config.servers {
                checks.push(check_server(&client, server).await);
            }
            let online = checks.iter().filter(|s| s.status == "ONLINE").count();
            let offline = checks.iter().filter(|s| s.status == "OFFLINE").count();
            let degraded = checks.iter().filter(|s| s.status == "DEGRADED").count();
            response(StatusCode::OK, json!({
                "ok": true,
                "checked_at": now(),
                "summary": {
                    "total": checks.len(),
                    "online": online,
                    "offline": offline,
                    "degraded": degraded
                },
                "servers": checks
            }))
        }
        "heartbeat" => {
            let id = params.get("id").cloned().unwrap_or_default();
            if id.is_empty() || id.len() > 80 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                return response(StatusCode::BAD_REQUEST, json!({"error": "ID de visitante inválido"}));
            }
            let visitor = Visitor {
                visitor_id: id.clone(),
                device: clean(params.get("device")),
                browser: clean(params.get("browser")),
                os: clean(params.get("os")),
                language: clean(params.get("language")),
                timezone: clean(params.get("timezone")),
                last_seen: now(),
            };
            let mut map = VISITORS.lock().unwrap_or_else(|e| e.into_inner());
            map.retain(|_, v| now().saturating_sub(v.last_seen) <= 90);
            map.insert(id, visitor);
            response(StatusCode::OK, json!({"ok": true, "expires_after_seconds": 90}))
        }
        "visitors" => {
            let mut map = VISITORS.lock().unwrap_or_else(|e| e.into_inner());
            map.retain(|_, v| now().saturating_sub(v.last_seen) <= 90);
            let list: Vec<Visitor> = map.values().cloned().collect();
            response(StatusCode::OK, json!({
                "ok": true,
                "active": list.len(),
                "visitors": list,
                "note": "Conteo temporal de esta instancia; puede reiniciarse o dividirse entre instancias serverless."
            }))
        }
        _ => response(StatusCode::NOT_FOUND, json!({"error": "Acción desconocida"}))
    }
}

fn clean(value: Option<&String>) -> String {
    value.map(|s| s.chars().take(80).collect()).unwrap_or_default()
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    run(service_fn(handler)).await
}
