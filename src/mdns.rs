use crate::adb::{new_hidden_command, resolve_adb_executable};
use mdns_sd::{ServiceDaemon, ServiceEvent};
use qrcode::{Color, QrCode};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;

const PAIRING_SERVICE: &str = "_adb-tls-pairing._tcp.local.";
const CONNECT_SERVICE: &str = "_adb-tls-connect._tcp.local.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MdnsServiceKind {
    Pairing,
    Connect,
}

#[derive(Debug, Clone)]
pub struct DiscoveredMdnsDevice {
    pub instance_name: String,
    pub service_kind: MdnsServiceKind,
    pub address: String,
}

#[derive(Debug, Clone)]
pub struct QrSession {
    pub service_name: String,
    pub password: String,
    pub qr_width: usize,
    pub qr_modules: Vec<bool>,
}

#[derive(Debug, Clone)]
pub enum MdnsUiEvent {
    DevicesUpdated(Vec<DiscoveredMdnsDevice>),
    QrPairResult { success: bool, message: String },
}

#[derive(Default)]
pub struct MdnsManager {
    devices: HashMap<String, DiscoveredMdnsDevice>,
    active_qr: Option<QrSession>,
}

pub type SharedMdns = Arc<Mutex<MdnsManager>>;

pub fn start_mdns_discovery(
    state: SharedMdns,
    tx: UnboundedSender<MdnsUiEvent>,
    rt_handle: tokio::runtime::Handle,
) {
    std::thread::spawn(move || {
        let Ok(daemon) = ServiceDaemon::new() else {
            return;
        };

        let pairing_rx = daemon.browse(PAIRING_SERVICE).ok();
        let connect_rx = daemon.browse(CONNECT_SERVICE).ok();

        let state_pairing = state.clone();
        let tx_pairing = tx.clone();
        let rt_pairing = rt_handle.clone();
        if let Some(rx) = pairing_rx {
            std::thread::spawn(move || {
                while let Ok(event) = rx.recv() {
                    handle_mdns_event(
                        &state_pairing,
                        &tx_pairing,
                        &rt_pairing,
                        MdnsServiceKind::Pairing,
                        event,
                    );
                }
            });
        }

        if let Some(rx) = connect_rx {
            while let Ok(event) = rx.recv() {
                handle_mdns_event(
                    &state,
                    &tx,
                    &rt_handle,
                    MdnsServiceKind::Connect,
                    event,
                );
            }
        }
    });
}

fn handle_mdns_event(
    state: &SharedMdns,
    tx: &UnboundedSender<MdnsUiEvent>,
    rt_handle: &tokio::runtime::Handle,
    kind: MdnsServiceKind,
    event: ServiceEvent,
) {
    match event {
        ServiceEvent::ServiceResolved(info) => {
            let fullname = info.get_fullname().to_string();
            let instance_name = fullname.split('.').next().unwrap_or(&fullname).to_string();
            let port = info.get_port();

            let ip_opt = info
                .get_addresses_v4()
                .into_iter()
                .next()
                .map(std::net::IpAddr::V4)
                .or_else(|| info.get_addresses().iter().next().map(|ip| ip.to_ip_addr()));

            let Some(ip) = ip_opt else {
                return;
            };

            let address = SocketAddr::new(ip, port).to_string();
            let device = DiscoveredMdnsDevice {
                instance_name: instance_name.clone(),
                service_kind: kind,
                address: address.clone(),
            };

            let mut qr_match: Option<(String, String)> = None;
            let snapshot = {
                let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
                guard.devices.insert(fullname, device);

                if kind == MdnsServiceKind::Pairing
                    && let Some(qr) = &guard.active_qr
                    && (instance_name == qr.service_name
                        || instance_name.starts_with(&qr.service_name))
                {
                    qr_match = Some((address, qr.password.clone()));
                    guard.active_qr = None;
                }

                let mut list: Vec<_> = guard.devices.values().cloned().collect();
                list.sort_by(|a, b| a.address.cmp(&b.address));
                list
            };

            let _ = tx.send(MdnsUiEvent::DevicesUpdated(snapshot));

            if let Some((pair_addr, password)) = qr_match {
                let tx_clone = tx.clone();
                rt_handle.spawn(async move {
                    let (_, adb_path) = resolve_adb_executable();
                    let output = new_hidden_command(&adb_path)
                        .args(["pair", &pair_addr, &password])
                        .output()
                        .await;

                    let (success, message) = match output {
                        Ok(out) => {
                            let text = format!(
                                "{} {}",
                                String::from_utf8_lossy(&out.stdout),
                                String::from_utf8_lossy(&out.stderr)
                            );
                            let ok = out.status.success()
                                && text.to_lowercase().contains("successfully paired");
                            let msg = if ok {
                                format!("扫码配对成功：{pair_addr}")
                            } else {
                                format!("扫码配对失败：{}", text.trim())
                            };
                            (ok, msg)
                        }
                        Err(e) => (false, format!("执行 adb pair 失败: {e}")),
                    };

                    let _ = tx_clone.send(MdnsUiEvent::QrPairResult { success, message });
                });
            }
        }
        ServiceEvent::ServiceRemoved(_ty, fullname) => {
            let snapshot = {
                let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
                guard.devices.remove(&fullname);
                let mut list: Vec<_> = guard.devices.values().cloned().collect();
                list.sort_by(|a, b| a.address.cmp(&b.address));
                list
            };
            let _ = tx.send(MdnsUiEvent::DevicesUpdated(snapshot));
        }
        _ => {}
    }
}

fn random_six_digits() -> u32 {
    let mut buf = [0u8; 8];
    if getrandom::fill(&mut buf).is_ok() {
        return (u64::from_le_bytes(buf) % 1_000_000) as u32;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    (nanos % 1_000_000) as u32
}

pub fn create_qr_session(state: &SharedMdns) -> QrSession {
    let service_suffix = random_six_digits();
    let pin = random_six_digits();
    let service_name = format!("ADB_WIFI_{service_suffix:06}");
    let password = format!("{pin:06}");
    let qr_payload = format!("WIFI:T:ADB;S:{service_name};P:{password};;");

    let (qr_width, qr_modules) = match QrCode::new(qr_payload.as_bytes()) {
        Ok(code) => {
            let width = code.width();
            let modules = code
                .to_colors()
                .into_iter()
                .map(|c| matches!(c, Color::Dark))
                .collect();
            (width, modules)
        }
        Err(_) => (0, Vec::new()),
    };

    let session = QrSession {
        service_name,
        password,
        qr_width,
        qr_modules,
    };

    let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
    guard.active_qr = Some(session.clone());
    session
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_qr_session_produces_valid_matrix() {
        let state = SharedMdns::default();
        let s1 = create_qr_session(&state);
        assert_eq!(s1.password.len(), 6);
        assert!(s1.qr_width > 0);
        assert_eq!(s1.qr_modules.len(), s1.qr_width * s1.qr_width);
    }

    #[test]
    fn socket_addr_formats_ipv6_with_brackets() {
        let ip: std::net::IpAddr = "fe80::1".parse().unwrap();
        assert_eq!(SocketAddr::new(ip, 5555).to_string(), "[fe80::1]:5555");
    }
}
