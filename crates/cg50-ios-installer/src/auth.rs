use crate::anisette::{self, AnisetteCandidate};
use crate::state::AppState;
use isideload::auth::apple_account::{AppleAccount, TwoFactorCallbackParams, TwoFactorCallbackResponse};
use std::sync::Arc;

pub fn resolve_candidates(mode: &str, custom: Option<&str>) -> Result<Vec<AnisetteCandidate>, String> {
    if mode == "auto" { return Ok(anisette::default_candidates()); }
    if mode == "custom" {
        let url = custom.unwrap_or("").trim().trim_end_matches('/').to_string();
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err("Custom Anisette URL must start with http:// or https://".into());
        }
        return Ok(vec![AnisetteCandidate { label: url.clone(), url, use_server_client_info: false }]);
    }
    anisette::default_candidates().into_iter().find(|c| c.url == mode)
        .map(|c| vec![c]).ok_or_else(|| format!("Unknown Anisette server: {mode}"))
}

pub async fn login_with_fallback(
    state: Arc<AppState>,
    email: &str,
    password: &str,
    candidates: &[AnisetteCandidate],
) -> Result<AppleAccount, String> {
    let mut last_err = String::new();
    for (idx, cand) in candidates.iter().enumerate() {
        state.set_active_server(cand.url.clone());
        state.set_stage(format!("Signing in via {} ({}/{})", cand.url, idx + 1, candidates.len()), 18);
        state.log(format!("Authenticating with Apple via {}...", cand.url));
        let provider = match anisette::build_provider(cand) {
            Ok(p) => p,
            Err(e) => { last_err = e; continue; }
        };
        let st_cb = Arc::clone(&state);
        let two_factor = move |params: TwoFactorCallbackParams| {
            let st = Arc::clone(&st_cb);
            async move {
                let (tx, rx) = tokio::sync::oneshot::channel();
                st.request_2fa(params, tx);
                Ok(rx.await.unwrap_or(TwoFactorCallbackResponse::Abort))
            }
        };
        match AppleAccount::builder(email).anisette_provider(provider).err_429_retries(Some(3)).login(password, two_factor).await {
            Ok(acc) => { state.log(format!("Apple sign-in succeeded via {}", cand.url)); return Ok(acc); }
            Err(e) => {
                let msg = format!("{e}");
                state.log(format!("Server {} failed: {}", cand.url, msg));
                last_err = msg.clone();
                if !should_retry_server(&msg) || idx + 1 >= candidates.len() { break; }
                state.log("Falling back to next Anisette server...");
            }
        }
    }
    if last_err.contains("-22406") {
        return Err("Apple rejected sign-in (-22406). Check that you entered your primary Apple Account email and main Apple Account password (not an App-Specific Password). Uppercase letters in your email are now lowercased automatically.".into());
    }
    Err(format!("Apple sign-in failed: {last_err}"))
}

pub fn should_retry_server(err: &str) -> bool {
    let l = err.to_ascii_lowercase();
    if ["-20101", "-22406", "incorrect", "locked", "abort"].iter().any(|k| l.contains(k)) { return false; }
    ["503", "502", "504", "500", "429", "anisette", "websocket", "timed out", "connect", "provision", "service unavailable"]
        .iter().any(|k| l.contains(k))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retries_503_not_bad_password() {
        assert!(should_retry_server("HTTP 503 Service Unavailable"));
        assert!(!should_retry_server("Auth error -20101: Your Apple ID or password was incorrect."));
    }
}
