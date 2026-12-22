use isideload::anisette::remote_v3::RemoteV3AnisetteProvider;
use isideload::util::fs_storage::FsStorage;
use serde::Serialize;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct AnisetteCandidate {
    pub url: String,
    pub label: String,
    pub use_server_client_info: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnisetteStatus {
    pub url: String,
    pub label: String,
    pub ok: bool,
    pub latency_ms: u64,
    pub detail: String,
}

pub fn default_candidates() -> Vec<AnisetteCandidate> {
    vec![
        AnisetteCandidate {
            url: "https://ani.iloader.app".to_string(),
            label: "ani.iloader.app (iLoader v3 Default)".to_string(),
            use_server_client_info: false,
        },
        AnisetteCandidate {
            url: "https://new.ani.sidestore.io".to_string(),
            label: "new.ani.sidestore.io (SideStore v3)".to_string(),
            use_server_client_info: false,
        },
        AnisetteCandidate {
            url: "https://mac-ani.jkcoxson.com".to_string(),
            label: "mac-ani.jkcoxson.com (Mac v3)".to_string(),
            use_server_client_info: false,
        },
        AnisetteCandidate {
            url: "https://ani.sidestore.io".to_string(),
            label: "ani.sidestore.io (SideStore Fallback)".to_string(),
            use_server_client_info: false,
        },
    ]
}

pub fn data_root() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("FxCG50Installer")
}

pub fn storage_dir_for(url: &str) -> PathBuf {
    let safe: String = url
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    data_root().join("anisette").join(safe)
}

pub fn cert_storage_dir() -> PathBuf {
    data_root().join("certs")
}

pub fn reset_anisette_cache() -> Result<(), String> {
    let dir = data_root().join("anisette");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("Failed clearing Anisette cache: {e}"))?;
    }
    Ok(())
}

pub fn build_provider(candidate: &AnisetteCandidate) -> Result<RemoteV3AnisetteProvider, String> {
    let dir = storage_dir_for(&candidate.url);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create Anisette dir: {e}"))?;
    let storage = Box::new(FsStorage::new(dir));
    let provider = RemoteV3AnisetteProvider::new(&candidate.url, storage, "0".to_string())
        .map_err(|e| format!("Anisette init error: {e}"))?;
    Ok(if candidate.use_server_client_info {
        provider.set_client_info_override(None)
    } else {
        provider
    })
}

pub async fn probe_servers() -> Vec<AnisetteStatus> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .user_agent("FxCG50Installer/0.1")
        .build()
        .unwrap_or_default();
    let mut handles = Vec::new();
    for c in default_candidates() {
        let client = client.clone();
        handles.push(tokio::spawn(async move {
            let t0 = Instant::now();
            let probe_url = format!("{}/v3/client_info", c.url.trim_end_matches('/'));
            match client.get(&probe_url).send().await {
                Ok(resp) if resp.status().is_success() => AnisetteStatus {
                    url: c.url,
                    label: c.label,
                    ok: true,
                    latency_ms: t0.elapsed().as_millis() as u64,
                    detail: format!("HTTP {}", resp.status().as_u16()),
                },
                Ok(resp) => AnisetteStatus {
                    url: c.url,
                    label: c.label,
                    ok: false,
                    latency_ms: t0.elapsed().as_millis() as u64,
                    detail: format!("HTTP {}", resp.status().as_u16()),
                },
                Err(e) => AnisetteStatus {
                    url: c.url,
                    label: c.label,
                    ok: false,
                    latency_ms: t0.elapsed().as_millis() as u64,
                    detail: e.to_string(),
                },
            }
        }));
    }
    let mut out = Vec::new();
    for h in handles {
        if let Ok(item) = h.await { out.push(item); }
    }
    out
}

pub async fn test_provisioning() -> Vec<AnisetteStatus> {
    let mut out = Vec::new();
    for c in default_candidates() {
        let t0 = Instant::now();
        let res: Result<String, String> = async {
            let p = build_provider(&c)?;
            let mut acc = isideload::auth::apple_account::AppleAccount::builder("probe@example.com")
                .anisette_provider(p)
                .build()
                .await
                .map_err(|e| format!("{e}"))?;
            let data = acc
                .anisette_generator
                .get_anisette_data(acc.grandslam_client.clone())
                .await
                .map_err(|e| format!("{e}"))?;
            Ok(format!("Provisioned OK (routing_info={})", data.routing_info))
        }
        .await;
        out.push(AnisetteStatus {
            url: c.url, label: c.label, ok: res.is_ok(),
            latency_ms: t0.elapsed().as_millis() as u64,
            detail: match res { Ok(s) => s, Err(e) => e },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_are_unique_and_https() {
        let list = default_candidates();
        assert!(list.len() >= 4);
        assert!(list.iter().all(|c| c.url.starts_with("https://")));
        assert_ne!(storage_dir_for(&list[0].url), storage_dir_for(&list[1].url));
    }
}
