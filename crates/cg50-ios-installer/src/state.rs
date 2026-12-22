use isideload::auth::apple_account::{TwoFactorCallbackParams, TwoFactorCallbackResponse};
use serde::Serialize;
use std::sync::Mutex;
use tokio::sync::oneshot;

#[derive(Debug, Clone, Serialize)]
pub struct JobSnapshot {
    pub status: String,
    pub stage: String,
    pub percent: u8,
    pub active_server: Option<String>,
    pub logs: Vec<String>,
    pub two_factor: Option<TwoFactorCallbackParams>,
    pub error: Option<String>,
    pub default_ipa: String,
}

pub struct AppState {
    pub csrf_token: String,
    job: Mutex<JobSnapshot>,
    two_factor_tx: Mutex<Option<oneshot::Sender<TwoFactorCallbackResponse>>>,
}

impl AppState {
    pub fn new(default_ipa: String) -> Self {
        Self {
            csrf_token: uuid::Uuid::new_v4().to_string(),
            job: Mutex::new(JobSnapshot {
                status: "idle".into(),
                stage: "Ready".into(),
                percent: 0,
                active_server: None,
                logs: Vec::new(),
                two_factor: None,
                error: None,
                default_ipa,
            }),
            two_factor_tx: Mutex::new(None),
        }
    }

    pub fn snapshot(&self) -> JobSnapshot { self.job.lock().unwrap().clone() }

    pub fn try_begin_job(&self) -> Result<(), String> {
        let mut g = self.job.lock().unwrap();
        if g.status == "running" || g.status == "needs_2fa" {
            return Err("An installation is already in progress".into());
        }
        g.status = "running".into();
        g.stage = "Starting installation".into();
        g.percent = 5;
        g.active_server = None;
        g.logs.clear();
        g.two_factor = None;
        g.error = None;
        Ok(())
    }

    pub fn log(&self, line: impl Into<String>) {
        let mut g = self.job.lock().unwrap();
        g.logs.push(line.into());
        if g.logs.len() > 200 { let cut = g.logs.len() - 200; g.logs.drain(0..cut); }
    }

    pub fn set_stage(&self, stage: impl Into<String>, percent: u8) {
        let mut g = self.job.lock().unwrap();
        g.stage = stage.into();
        g.percent = percent.min(100);
        if g.status == "needs_2fa" { g.status = "running".into(); g.two_factor = None; }
    }

    pub fn set_active_server(&self, url: impl Into<String>) {
        self.job.lock().unwrap().active_server = Some(url.into());
    }
}

impl AppState {
    pub fn request_2fa(
        &self,
        params: TwoFactorCallbackParams,
        tx: oneshot::Sender<TwoFactorCallbackResponse>,
    ) {
        *self.two_factor_tx.lock().unwrap() = Some(tx);
        let mut g = self.job.lock().unwrap();
        g.status = "needs_2fa".into();
        g.stage = "Waiting for Apple 2FA verification".into();
        g.two_factor = Some(params);
    }

    pub fn submit_2fa(&self, resp: TwoFactorCallbackResponse) -> Result<(), String> {
        let tx = self.two_factor_tx.lock().unwrap().take()
            .ok_or_else(|| "No active 2FA prompt waiting".to_string())?;
        {
            let mut g = self.job.lock().unwrap();
            g.status = "running".into();
            g.stage = "Verifying 2FA code with Apple".into();
            g.two_factor = None;
        }
        tx.send(resp).map_err(|_| "Auth task already finished".into())
    }

    pub fn finish_ok(&self) {
        *self.two_factor_tx.lock().unwrap() = None;
        let mut g = self.job.lock().unwrap();
        g.status = "succeeded".into();
        g.stage = "Installed FxCG50 on iPhone".into();
        g.percent = 100;
        g.two_factor = None;
        g.error = None;
    }

    pub fn finish_err(&self, err: impl Into<String>) {
        let msg = err.into();
        *self.two_factor_tx.lock().unwrap() = None;
        let mut g = self.job.lock().unwrap();
        g.status = "failed".into();
        g.stage = "Installation failed".into();
        g.two_factor = None;
        g.error = Some(msg.clone());
        g.logs.push(format!("ERROR: {msg}"));
    }
}
