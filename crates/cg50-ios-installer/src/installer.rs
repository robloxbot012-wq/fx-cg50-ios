use crate::{anisette, auth, devices, state::AppState};
use isideload::dev::developer_session::DeveloperSession;
use isideload::dev::devices::DevicesApi;
use isideload::sideload::builder::{
    ExtensionsBehavior, ExtensionsBehaviorSelection, MaxCertsBehavior, SideloaderBuilder, TeamSelection,
};
use isideload::util::callbacks::{ExtensionsBehaviorCallbackBox, MaxCertsCallbackBox};
use isideload::util::device::IdeviceInfo;
use isideload::util::fs_storage::FsStorage;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Deserialize)]
pub struct InstallRequest {
    pub udid: String, pub ipa_path: String, pub apple_id: String, pub password: String,
    pub anisette_mode: String, pub custom_anisette_url: Option<String>, pub revoke_certs: bool,
}

pub async fn run_install(state: Arc<AppState>, mut req: InstallRequest) {
    let result = execute_install(Arc::clone(&state), &mut req).await;
    req.password.clear();
    match result { Ok(()) => state.finish_ok(), Err(e) => state.finish_err(e) }
}

async fn execute_install(state: Arc<AppState>, req: &mut InstallRequest) -> Result<(), String> {
    let ipa = PathBuf::from(req.ipa_path.trim());
    if !ipa.is_file() { return Err(format!("IPA file not found: {}", ipa.display())); }
    let email = normalize_email(&req.apple_id);
    if email.is_empty() || req.password.is_empty() { return Err("Apple ID and password are required".into()); }

    state.set_stage("Connecting to iPhone over USB", 10);
    let provider = devices::provider_for_udid(&req.udid).await?;
    let dev = IdeviceInfo::from_device(&provider).await
        .map_err(|e| format!("Cannot start lockdown session (unlock iPhone and tap Trust): {e}"))?;
    state.log(format!("Connected to {} ({})", dev.name, dev.udid));

    let candidates = auth::resolve_candidates(&req.anisette_mode, req.custom_anisette_url.as_deref())?;
    let mut account = auth::login_with_fallback(Arc::clone(&state), &email, &req.password, &candidates).await?;
    req.password.clear();

    state.set_stage("Opening Apple developer session", 28);
    let dev_session = DeveloperSession::from_account(&mut account).await
        .map_err(|e| format!("Failed opening developer session: {e}"))?;
    let cert_dir = anisette::cert_storage_dir();
    std::fs::create_dir_all(&cert_dir).map_err(|e| format!("Cannot create cert dir: {e}"))?;
    let max_certs = if req.revoke_certs { MaxCertsBehavior::Revoke } else { MaxCertsBehavior::Error };
    let mut loader = SideloaderBuilder::<MaxCertsCallbackBox, ExtensionsBehaviorCallbackBox>::new(dev_session, email)
        .team_selection(TeamSelection::First).machine_name("FxCG50Installer".into())
        .storage(Box::new(FsStorage::new(cert_dir))).max_certs_behavior(max_certs)
        .extensions_behavior(ExtensionsBehaviorSelection::Fixed(ExtensionsBehavior::RegisterAll))
        .delete_app_after_install(true).build();

    state.set_stage("Registering iPhone & provisioning profile", 32);
    let team = loader.get_team().await.map_err(|e| format!("Team lookup failed: {e}"))?;
    state.log(format!("Using Apple team {} ({})", team.name.as_deref().unwrap_or("Personal Team"), team.team_id));
    loader.get_dev_session().ensure_device_registered(&team, &dev.name, &dev.udid, None).await
        .map_err(|e| format!("Device registration failed: {e}"))?;

    state.set_stage("Signing FxCG50.app", 38);
    let st_s = Arc::clone(&state);
    let (signed_path, _) = loader.sign_app(ipa, Some(team), false, Some(move |p: f32| {
        let st = Arc::clone(&st_s);
        async move { st.set_stage("Signing FxCG50.app", (38.0 + p.clamp(0.0, 1.0) * 30.0) as u8); }
    }), None, Some(&dev.udid)).await.map_err(|e| format!("Signing failed: {e}"))?;

    state.set_stage("Uploading FxCG50.app to iPhone", 68);
    let st_i = Arc::clone(&state);
    let res = isideload::sideload::install::install_app(&provider, &signed_path, move |p| {
        let label = if p < 70 { "Uploading FxCG50.app to iPhone" } else { "Installing FxCG50 on iPhone" };
        st_i.set_stage(label, (68 + ((p.min(100) * 31) / 100) as u8).min(99));
    }).await;
    let _ = std::fs::remove_dir_all(&signed_path);
    res.map_err(|e| format!("Device install failed: {e}"))?;
    state.log("FxCG50 installed! On iPhone open Settings -> General -> VPN & Device Management -> Trust your Apple ID.");
    Ok(())
}

pub fn normalize_email(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalizes_apple_id_to_lowercase() {
        assert_eq!(normalize_email("  User.Example@iCloud.COM "), "user.example@icloud.com");
    }
}
