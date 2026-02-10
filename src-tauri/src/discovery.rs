use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

const SERVICE_TYPE: &str = "_transfer._tcp.local.";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub os_type: String,
}

pub type DeviceList = Arc<RwLock<HashMap<String, DeviceInfo>>>;

pub fn create_device_list() -> DeviceList {
    Arc::new(RwLock::new(HashMap::new()))
}

/// Register this device as an mDNS service on the LAN
pub fn register_service(
    mdns: &ServiceDaemon,
    device_id: &str,
    device_name: &str,
    ip: &str,
    port: u16,
) -> Result<(), String> {
    let properties = vec![("id", device_id), ("os", std::env::consts::OS)];

    let service_info = ServiceInfo::new(
        SERVICE_TYPE,
        device_name,
        &format!("{}.", device_name),
        ip,
        port,
        &properties[..],
    )
    .map_err(|e| format!("Failed to create service info: {}", e))?;

    mdns.register(service_info)
        .map_err(|e| format!("Failed to register mDNS service: {}", e))?;

    log::info!(
        "mDNS service registered: {} at {}:{}",
        device_name,
        ip,
        port
    );
    Ok(())
}

/// Browse the LAN for other Transfer instances
pub fn start_browsing(
    mdns: &ServiceDaemon,
    device_list: DeviceList,
    my_device_id: String,
    app_handle: tauri::AppHandle,
) {
    let receiver = mdns.browse(SERVICE_TYPE).expect("Failed to browse mDNS");

    tokio::spawn(async move {
        while let Ok(event) = receiver.recv_async().await {
            match event {
                ServiceEvent::ServiceResolved(info) => {
                    let props = info.get_properties();
                    let id = props
                        .get_property_val_str("id")
                        .unwrap_or_default()
                        .to_string();

                    // Skip self
                    if id == my_device_id {
                        continue;
                    }

                    let os_type = props
                        .get_property_val_str("os")
                        .unwrap_or_default()
                        .to_string();

                    let ip = info
                        .get_addresses()
                        .iter()
                        .find(|addr| addr.is_ipv4())
                        .map(|a| a.to_string())
                        .unwrap_or_default();

                    if ip.is_empty() {
                        continue;
                    }

                    let device = DeviceInfo {
                        id: id.clone(),
                        name: info
                            .get_fullname()
                            .split('.')
                            .next()
                            .unwrap_or("Unknown")
                            .to_string(),
                        ip,
                        port: info.get_port(),
                        os_type,
                    };

                    log::info!("Discovered device: {:?}", device);

                    device_list.write().await.insert(id, device);

                    // Notify frontend
                    let devices: Vec<DeviceInfo> =
                        device_list.read().await.values().cloned().collect();
                    let _ = app_handle.emit("devices-changed", &devices);
                }
                ServiceEvent::ServiceRemoved(_type, fullname) => {
                    let mut list = device_list.write().await;
                    let key = list
                        .iter()
                        .find(|(_, v)| fullname.contains(&v.name))
                        .map(|(k, _)| k.clone());
                    if let Some(k) = key {
                        log::info!("Device removed: {}", k);
                        list.remove(&k);
                    }
                    drop(list);

                    let devices: Vec<DeviceInfo> =
                        device_list.read().await.values().cloned().collect();
                    let _ = app_handle.emit("devices-changed", &devices);
                }
                _ => {}
            }
        }
    });
}
