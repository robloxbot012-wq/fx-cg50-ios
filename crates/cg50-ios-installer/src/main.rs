mod anisette;
mod auth;
mod devices;
mod http;
mod installer;
mod routes;
mod state;

use state::AppState;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let _ = isideload::init();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--list-devices") {
        match devices::list_devices().await {
            Ok(list) => println!("{}", serde_json::to_string_pretty(&list).unwrap()),
            Err(e) => { eprintln!("{e}"); std::process::exit(1); }
        }
        return;
    }
    if args.iter().any(|a| a == "--probe-anisette") {
        println!("{}", serde_json::to_string_pretty(&anisette::probe_servers().await).unwrap());
        return;
    }
    if args.iter().any(|a| a == "--test-anisette") {
        println!("{}", serde_json::to_string_pretty(&anisette::test_provisioning().await).unwrap());
        return;
    }

    let no_open = args.iter().any(|a| a == "--no-open");
    let port = args.windows(2).find(|w| w[0] == "--port").and_then(|w| w[1].parse().ok()).unwrap_or(4175);
    let listener = match TcpListener::bind(("127.0.0.1", port)).await {
        Ok(l) => l,
        Err(_) => TcpListener::bind(("127.0.0.1", 0)).await.expect("Failed to bind 127.0.0.1"),
    };
    let actual_port = listener.local_addr().unwrap().port();
    let url = format!("http://127.0.0.1:{actual_port}/");
    let default_ipa = find_default_ipa();

    println!("FxCG50 iOS Installer listening at {url}");
    if !default_ipa.is_empty() { println!("Pre-selected IPA: {default_ipa}"); }
    if !no_open { open_browser(&url); }

    http::serve(listener, Arc::new(AppState::new(default_ipa))).await;
}

fn find_default_ipa() -> String {
    let mut roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() { roots.push(cwd); }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().skip(1).take(4) { roots.push(anc.to_path_buf()); }
    }
    for root in roots {
        let c = root.join("dist-ios").join("FxCG50-unsigned.ipa");
        if c.is_file() { return c.to_string_lossy().into_owned(); }
    }
    PathBuf::from("dist-ios").join("FxCG50-unsigned.ipa").to_string_lossy().into_owned()
}

fn open_browser(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}
