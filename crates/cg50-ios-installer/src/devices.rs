use idevice::lockdown::LockdownClient;
use idevice::provider::{IdeviceProvider, UsbmuxdProvider};
use idevice::usbmuxd::{Connection, UsbmuxdAddr, UsbmuxdConnection};
use idevice::IdeviceService;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ConnectedDevice {
    pub udid: String,
    pub name: String,
    pub ios_version: String,
    pub product_type: String,
    pub connection: String,
    pub paired: bool,
    pub note: Option<String>,
}

pub async fn list_devices() -> Result<Vec<ConnectedDevice>, String> {
    let mut mux = UsbmuxdConnection::default()
        .await
        .map_err(|e| format!("Cannot reach Apple Mobile Device Service (usbmuxd): {e}"))?;
    let raw = mux
        .get_devices()
        .await
        .map_err(|e| format!("Failed to list USB devices: {e}"))?;

    let addr = UsbmuxdAddr::default();
    let mut devices = Vec::new();
    for dev in raw {
        let conn = match &dev.connection_type {
            Connection::Usb => "USB".to_string(),
            Connection::Network(ip) => format!("Wi-Fi ({ip})"),
            Connection::Unknown(s) => s.clone(),
        };
        let provider = dev.to_provider(addr.clone(), "FxCG50Installer");
        let info = query_device_info(&provider, &dev.udid, conn).await;
        devices.push(info);
    }
    devices.sort_by_key(|d| d.connection != "USB");
    Ok(devices)
}

async fn query_device_info(
    provider: &UsbmuxdProvider,
    udid: &str,
    connection: String,
) -> ConnectedDevice {
    let mut info = ConnectedDevice {
        udid: udid.to_string(),
        name: "Apple iOS Device".to_string(),
        ios_version: "Unknown".to_string(),
        product_type: "iPhone".to_string(),
        connection,
        paired: false,
        note: None,
    };
    let mut lock = match LockdownClient::connect(provider).await {
        Ok(c) => c,
        Err(e) => {
            info.note = Some(format!("Unlock iPhone and reconnect USB ({e})"));
            return info;
        }
    };
    if let Ok(v) = lock.get_value(Some("DeviceName"), None).await {
        if let Some(s) = v.as_string() { info.name = s.to_string(); }
    }
    if let Ok(v) = lock.get_value(Some("ProductVersion"), None).await {
        if let Some(s) = v.as_string() { info.ios_version = s.to_string(); }
    }
    if let Ok(v) = lock.get_value(Some("ProductType"), None).await {
        if let Some(s) = v.as_string() { info.product_type = s.to_string(); }
    }
    match provider.get_pairing_file().await {
        Ok(pair) => match lock.start_session(&pair).await {
            Ok(_) => {
                info.paired = true;
                if let Ok(v) = lock.get_value(Some("DeviceName"), None).await {
                    if let Some(s) = v.as_string() { info.name = s.to_string(); }
                }
            }
            Err(_) => {
                info.note = Some("Unlock iPhone and tap Trust This Computer".to_string());
            }
        },
        Err(_) => {
            info.note = Some("Unlock iPhone and tap Trust This Computer".to_string());
        }
    }
    info
}

pub async fn provider_for_udid(udid: &str) -> Result<UsbmuxdProvider, String> {
    let mut mux = UsbmuxdConnection::default()
        .await
        .map_err(|e| format!("Cannot reach usbmuxd: {e}"))?;
    let dev = mux
        .get_device(udid)
        .await
        .map_err(|e| format!("Selected iPhone ({udid}) is not connected: {e}"))?;
    Ok(dev.to_provider(UsbmuxdAddr::default(), "FxCG50Installer"))
}
