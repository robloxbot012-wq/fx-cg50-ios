use crate::{anisette, devices, installer::{self, InstallRequest}, state::AppState};
use isideload::auth::apple_account::TwoFactorCallbackResponse;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

const UI_HTML: &str = include_str!("ui.html");
const UI_CSS: &str = include_str!("ui.css");
const UI_JS: &str = include_str!("ui.js");

pub struct HttpReply { pub status: &'static str, pub content_type: &'static str, pub body: Vec<u8> }

#[derive(Deserialize)]
struct TwoFactorAction { action: String, code: Option<String>, number_id: Option<u32> }

pub async fn dispatch(
    state: Arc<AppState>, method: &str, path: &str, csrf_header: Option<&str>, body: &[u8],
) -> HttpReply {
    if method == "POST" && csrf_header != Some(state.csrf_token.as_str()) {
        return json_reply("403 Forbidden", json!({"error": "Invalid session token"}));
    }
    match (method, path) {
        ("GET", "/") => HttpReply {
            status: "200 OK", content_type: "text/html; charset=utf-8",
            body: UI_HTML.replace("{{CSRF_TOKEN}}", &state.csrf_token).into_bytes(),
        },
        ("GET", "/ui.css") => HttpReply { status: "200 OK", content_type: "text/css; charset=utf-8", body: UI_CSS.as_bytes().to_vec() },
        ("GET", "/ui.js") => HttpReply { status: "200 OK", content_type: "application/javascript; charset=utf-8", body: UI_JS.as_bytes().to_vec() },
        ("GET", "/api/status") => json_reply("200 OK", json!(state.snapshot())),
        ("GET", "/api/devices") => match devices::list_devices().await {
            Ok(list) => json_reply("200 OK", json!({"devices": list, "error": null})),
            Err(e) => json_reply("200 OK", json!({"devices": [], "error": e})),
        },
        ("GET", "/api/anisette") => json_reply("200 OK", json!({"servers": anisette::probe_servers().await})),
        ("POST", "/api/reset-anisette") => match anisette::reset_anisette_cache() {
            Ok(()) => json_reply("200 OK", json!({"ok": true})),
            Err(e) => json_reply("500 Internal Server Error", json!({"error": e})),
        },
        ("POST", "/api/install") => {
            let req: InstallRequest = match serde_json::from_slice(body) {
                Ok(r) => r, Err(e) => return json_reply("400 Bad Request", json!({"error": e.to_string()})),
            };
            if let Err(e) = state.try_begin_job() { return json_reply("409 Conflict", json!({"error": e})); }
            tokio::spawn(installer::run_install(state, req));
            json_reply("202 Accepted", json!({"ok": true}))
        }
        ("POST", "/api/2fa") => {
            let act: TwoFactorAction = match serde_json::from_slice(body) {
                Ok(a) => a, Err(e) => return json_reply("400 Bad Request", json!({"error": e.to_string()})),
            };
            let resp = match act.action.as_str() {
                "submit_code" => TwoFactorCallbackResponse::SubmitCode(act.code.unwrap_or_default()),
                "send_sms" => TwoFactorCallbackResponse::SendSms(act.number_id.unwrap_or(1)),
                "send_to_devices" => TwoFactorCallbackResponse::SendToDevices,
                "resend" => TwoFactorCallbackResponse::ResendCode,
                _ => TwoFactorCallbackResponse::Abort,
            };
            match state.submit_2fa(resp) {
                Ok(()) => json_reply("200 OK", json!({"ok": true})),
                Err(e) => json_reply("409 Conflict", json!({"error": e})),
            }
        }
        _ => json_reply("404 Not Found", json!({"error": "Not found"})),
    }
}

fn json_reply(status: &'static str, value: serde_json::Value) -> HttpReply {
    HttpReply {
        status, content_type: "application/json; charset=utf-8",
        body: serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn csrf_rejects_unauthenticated_post_and_root_is_offline() {
        let st = Arc::new(AppState::new("dist-ios/FxCG50-unsigned.ipa".into()));
        let bad = dispatch(Arc::clone(&st), "POST", "/api/reset-anisette", None, b"{}").await;
        assert_eq!(bad.status, "403 Forbidden");
        let root = dispatch(Arc::clone(&st), "GET", "/", None, b"").await;
        assert_eq!(root.status, "200 OK");
        let html = String::from_utf8(root.body).unwrap();
        assert!(html.contains(&st.csrf_token));
        assert!(!html.contains("cdn.jsdelivr") && !html.contains("fonts.googleapis"));
    }
}
