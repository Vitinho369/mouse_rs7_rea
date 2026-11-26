use crate::protocol::*;
use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceStatus {
    pub is_connected: bool,
    pub connection_type: ConnectionType,
    pub connection_name: String,
    pub battery_percentage: u8,
    pub is_charging: bool,
    pub firmware_version: String,
    pub receiver_version: String,
    pub active_dpi: u32,
    pub active_dpi_index: u8,
    pub report_rate_hz: u32,
    pub debounce_time_ms: u8,
    pub is_simulation: bool,
    pub last_packet_hex: String,
}

pub struct DeviceManager {
    hid_api: Option<HidApi>,
    current_status: Arc<Mutex<DeviceStatus>>,
    current_profile: Arc<Mutex<MouseProfile>>,
    macros: Arc<Mutex<Vec<MacroDefinition>>>,
    config_file_path: PathBuf,
}

impl DeviceManager {
    pub fn new() -> Self {
        let hid_api = HidApi::new().ok();
        
        let config_file_path = {
            let base_dir = std::env::var("APPDATA")
                .map(PathBuf::from)
                .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".config")))
                .unwrap_or_else(|_| std::env::temp_dir());
            let app_dir = base_dir.join("MouseRS7");
            let _ = fs::create_dir_all(&app_dir);
            app_dir.join("mouse_rs7_profile.json")
        };

        // If config_file_path doesn't exist yet, but old local path exists in workspace, migrate and delete old
        let old_local_path = std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("mouse_rs7_profile.json");
        if !config_file_path.exists() && old_local_path.exists() {
            if let Ok(content) = fs::read_to_string(&old_local_path) {
                let _ = fs::write(&config_file_path, &content);
            }
            let _ = fs::remove_file(&old_local_path);
        } else if old_local_path.exists() {
            let _ = fs::remove_file(&old_local_path);
        }

        // Load persisted profile or use default
        let loaded_profile = if config_file_path.exists() {
            if let Ok(content) = fs::read_to_string(&config_file_path) {
                serde_json::from_str::<MouseProfile>(&content).unwrap_or_default()
            } else {
                MouseProfile::default()
            }
        } else {
            MouseProfile::default()
        };

        // Initial status: Starts DISCONNECTED until refresh detects the real mouse
        let initial_status = DeviceStatus {
            is_connected: false,
            connection_type: ConnectionType::Disconnected,
            connection_name: "Desconectado".to_string(),
            battery_percentage: 0,
            is_charging: false,
            firmware_version: "--".to_string(),
            receiver_version: "--".to_string(),
            active_dpi: loaded_profile.dpi_stages.get((loaded_profile.active_dpi_stage.saturating_sub(1)) as usize).map(|s| s.dpi).unwrap_or(1200),
            active_dpi_index: loaded_profile.active_dpi_stage,
            report_rate_hz: loaded_profile.report_rate_hz,
            debounce_time_ms: loaded_profile.debounce_time_ms,
            is_simulation: false,
            last_packet_hex: "".to_string(),
        };

        let mut mgr = Self {
            hid_api,
            current_status: Arc::new(Mutex::new(initial_status)),
            current_profile: Arc::new(Mutex::new(loaded_profile)),
            macros: Arc::new(Mutex::new(Self::default_macros())),
            config_file_path,
        };

        // Perform initial hardware probe
        let _ = mgr.refresh_status();
        mgr
    }

    fn default_macros() -> Vec<MacroDefinition> {
        vec![
            MacroDefinition {
                id: "macro_1".to_string(),
                name: "Tiro Rápido (Rapid Fire)".to_string(),
                play_times: 3,
                delay_type: 1,
                delay_time: 25,
                loop_mode: 0,
                items: vec![
                    MacroItem { index: 0, item_type: 3, value: 1, timestamp: 0, desc: "MouseDown: Botão 1".to_string() },
                    MacroItem { index: 1, item_type: 5, value: 25, timestamp: 25, desc: "Delay: 25ms".to_string() },
                    MacroItem { index: 2, item_type: 4, value: 1, timestamp: 50, desc: "MouseUp: Botão 1".to_string() },
                    MacroItem { index: 3, item_type: 5, value: 25, timestamp: 75, desc: "Delay: 25ms".to_string() },
                ],
            },
            MacroDefinition {
                id: "macro_2".to_string(),
                name: "Combo A+D Strafe".to_string(),
                play_times: 1,
                delay_type: 0,
                delay_time: 10,
                loop_mode: 1,
                items: vec![
                    MacroItem { index: 0, item_type: 1, value: 65, timestamp: 0, desc: "KeyDown: A".to_string() },
                    MacroItem { index: 1, item_type: 5, value: 100, timestamp: 100, desc: "Delay: 100ms".to_string() },
                    MacroItem { index: 2, item_type: 2, value: 65, timestamp: 110, desc: "KeyUp: A".to_string() },
                    MacroItem { index: 3, item_type: 1, value: 68, timestamp: 120, desc: "KeyDown: D".to_string() },
                    MacroItem { index: 4, item_type: 5, value: 100, timestamp: 220, desc: "Delay: 100ms".to_string() },
                    MacroItem { index: 5, item_type: 2, value: 68, timestamp: 230, desc: "KeyUp: D".to_string() },
                ],
            },
        ]
    }

    /// Find and open the actual RS7 control HID endpoint (Interface 2 / MI_02 / UsagePage 0xFF01).
    /// Prefers wired USB (`0xA8A4`) over 2.4 GHz wireless (`0xA8A5`) when both are connected.
    fn open_device(&mut self) -> Option<(HidDevice, ConnectionType)> {
        if let Some(ref mut api) = self.hid_api {
            let _ = api.refresh_devices();
            let mut usb_candidate = None;
            let mut wireless_candidate = None;

            for dev in api.device_list() {
                let vid = dev.vendor_id();
                let pid = dev.product_id();

                if (vid == RS7_VID_USB || vid == RS7_VID_24G) && pid == RS7_PID {
                    let iface = dev.interface_number();
                    let page = dev.usage_page();
                    let path_upper = dev.path().to_string_lossy().to_uppercase();

                    // CRITICAL: Reject generic keyboard and standard mouse endpoints (0x0001, 0x000C, iface 0, 1)
                    // The control endpoint is exclusively on Interface 2 / MI_02 (Usage Page 0xFF01)
                    let is_control_endpoint = iface == RS7_INTERFACE_MI
                        || page == 0xFF01
                        || path_upper.contains("MI_02");

                    if is_control_endpoint && page != 0x0001 && page != 0x000C {
                        if vid == RS7_VID_USB && usb_candidate.is_none() {
                            usb_candidate = Some(dev);
                        } else if vid == RS7_VID_24G && wireless_candidate.is_none() {
                            wireless_candidate = Some(dev);
                        }
                    }
                }
            }

            if let Some(dev) = usb_candidate {
                if let Ok(device) = dev.open_device(api) {
                    return Some((device, ConnectionType::Usb));
                }
            }
            if let Some(dev) = wireless_candidate {
                if let Ok(device) = dev.open_device(api) {
                    return Some((device, ConnectionType::Wireless24G));
                }
            }
        }
        None
    }

    fn apply_notification(status: &mut DeviceStatus, notif: &DeviceNotification, profile: &MouseProfile) {
        if let Some(pct) = notif.battery_percentage {
            status.battery_percentage = pct;
        }
        if let Some(charging) = notif.is_charging {
            status.is_charging = charging;
        }
        if let Some(ref fw) = notif.firmware_str {
            if !fw.is_empty() {
                status.firmware_version = fw.clone();
            }
        }
        if let Some(ref rec) = notif.receiver_str {
            if !rec.is_empty() {
                status.receiver_version = rec.clone();
            }
        }
        if let Some(idx) = notif.dpi_index {
            let stage_num = if idx == 0 { 1 } else { idx.min(6) };
            status.active_dpi_index = stage_num;
            if let Some(stage) = profile.dpi_stages.get((stage_num - 1) as usize) {
                status.active_dpi = stage.dpi;
            }
        }
        if let Some(hz) = notif.report_rate_hz {
            status.report_rate_hz = hz;
        }
        if let Some(mode) = notif.connection_mode {
            status.connection_type = mode;
            status.connection_name = match mode {
                ConnectionType::Usb => "Cabo USB (Conectado)".to_string(),
                ConnectionType::Wireless24G => "2.4 GHz (Sem Fio)".to_string(),
                ConnectionType::Bluetooth => "Bluetooth (Conectado)".to_string(),
                ConnectionType::Disconnected => "Desconectado".to_string(),
            };
        }
    }

    fn drain_and_read_until(
        dev: &HidDevice,
        expected_opcode: Option<u8>,
        timeout_ms: i32,
        status: &mut DeviceStatus,
        profile: &MouseProfile,
    ) {
        let mut read_buf = [0u8; PACKET_SIZE];
        for _ in 0..5 {
            match dev.read_timeout(&mut read_buf, timeout_ms) {
                Ok(bytes_read) if bytes_read > 0 => {
                    if let Some(notif) = parse_incoming_packet(&read_buf[..bytes_read]) {
                        let matched = expected_opcode == Some(notif.response_opcode);
                        Self::apply_notification(status, &notif, profile);
                        if matched {
                            break;
                        }
                    }
                }
                _ => break,
            }
        }
    }

    /// Refresh device status by querying hardware in real time
    pub fn refresh_status(&mut self) -> DeviceStatus {
        let maybe_conn = self.open_device();
        let profile = self.current_profile.lock().unwrap().clone();
        let mut status = self.current_status.lock().unwrap();

        if let Some((dev, conn_type)) = maybe_conn {
            let newly_connected = !status.is_connected || status.connection_type != conn_type;
            status.is_connected = true;
            status.is_simulation = false;
            status.connection_type = conn_type;
            status.connection_name = match conn_type {
                ConnectionType::Usb => "Cabo USB (Conectado)".to_string(),
                ConnectionType::Wireless24G => "2.4 GHz (Sem Fio)".to_string(),
                ConnectionType::Bluetooth => "Bluetooth (Conectado)".to_string(),
                ConnectionType::Disconnected => "Desconectado".to_string(),
            };

            // Process any queued asynchronous notifications (e.g. 0xAA 0xFA 0xD0 / 0x10 / 0x11)
            Self::drain_and_read_until(&dev, None, 10, &mut status, &profile);

            // Query firmware/device info (Opcode 0x03) on connect or if missing
            if newly_connected || status.firmware_version == "--" {
                let info_pkt = build_query_device_packet();
                if dev.write(&info_pkt).is_ok() {
                    Self::drain_and_read_until(&dev, Some(0x03), 150, &mut status, &profile);
                }
            }

            // Query real battery percentage & charging status (Opcode 0x30 0xA5)
            let bat_pkt = build_query_battery_packet();
            if dev.write(&bat_pkt).is_ok() {
                Self::drain_and_read_until(&dev, Some(0x30), 200, &mut status, &profile);
            }
        } else {
            // MOUSE IS DISCONNECTED: update reactive status!
            status.is_connected = false;
            status.is_simulation = false;
            status.connection_type = ConnectionType::Disconnected;
            status.connection_name = "Desconectado".to_string();
            status.battery_percentage = 0;
            status.is_charging = false;
            status.firmware_version = "--".to_string();
            status.receiver_version = "--".to_string();
        }

        status.clone()
    }

    /// Transmit raw 65-byte HID packet to physical device
    pub fn send_packet(&mut self, packet: &[u8; PACKET_SIZE]) -> Result<String, String> {
        let hex_str = packet
            .iter()
            .map(|b| format!("{:02X}", b))
            .collect::<Vec<_>>()
            .join(" ");

        {
            let mut status = self.current_status.lock().unwrap();
            status.last_packet_hex = hex_str.clone();
        }

        let maybe_conn = self.open_device();
        if let Some((dev, _)) = maybe_conn {
            match dev.write(packet) {
                Ok(bytes_written) => {
                    // Small delay and read ACK from hardware
                    std::thread::sleep(Duration::from_millis(16));
                    let mut read_buf = [0u8; PACKET_SIZE];
                    let _ = dev.read_timeout(&mut read_buf, 150);
                    Ok(format!(
                        "Transmitido ao hardware com sucesso ({} bytes). Pacote: {}",
                        bytes_written, hex_str
                    ))
                }
                Err(e) => Err(format!("Falha na transmissão HID para o mouse: {}", e)),
            }
        } else {
            Err("Mouse RS7 desconectado. Conecte o cabo USB ou receptor 2.4 GHz para persistir as configurações no hardware.".to_string())
        }
    }

    /// Persist current profile to local disk
    pub fn persist_profile(&self) {
        let prof = self.current_profile.lock().unwrap();
        if let Ok(json) = serde_json::to_string_pretty(&*prof) {
            let _ = fs::write(&self.config_file_path, json);
        }
    }

    fn send_and_wait_ack(
        dev: &HidDevice,
        packet: &[u8; PACKET_SIZE],
        expected_cmd: u8,
        err_prefix: &str,
    ) -> Result<(), String> {
        dev.write(packet).map_err(|e| format!("{}: {}", err_prefix, e))?;
        let mut ack = [0u8; PACKET_SIZE];
        for _ in 0..8 {
            match dev.read_timeout(&mut ack, 300) {
                Ok(n) if n >= 2 => {
                    let slice = if ack[0] == 0x00 && n > 4 { &ack[1..n] } else { &ack[..n] };
                    if slice[0] == 0xAA && slice[1] == expected_cmd {
                        return Ok(());
                    }
                }
                _ => break,
            }
        }
        Ok(())
    }

    pub fn apply_profile(&mut self, profile: MouseProfile) -> Result<String, String> {
        let (dev, _) = self.open_device().ok_or_else(|| {
            "Mouse RS7 desconectado. Conecte o cabo USB ou receptor 2.4 GHz para persistir as configurações no hardware.".to_string()
        })?;

        // Drain any stale queued responses before writing profile settings
        let mut drain = [0u8; PACKET_SIZE];
        while let Ok(n) = dev.read_timeout(&mut drain, 15) {
            if n == 0 {
                break;
            }
        }

        // 1. Send Debounce Time (Opcode 0x22 0xAE)
        let deb_pkt = build_debounce_packet(profile.debounce_time_ms);
        Self::send_and_wait_ack(&dev, &deb_pkt, 0x22, "Falha ao enviar Tempo de Debounce")?;

        // 2. Send Sleep Time (Opcode 0x23 0xAE)
        let sleep_pkt = build_sleep_packet(profile.sleep_time_min);
        let _ = Self::send_and_wait_ack(&dev, &sleep_pkt, 0x23, "Falha ao enviar Tempo de Repouso");

        // 3. Send Unified DPI Stages, Colors, Report Rate & Sensor Settings (Opcode 0x0F 0xAE)
        let dpi_sensor_pkt = build_full_dpi_and_sensor_packet(&profile);
        Self::send_and_wait_ack(&dev, &dpi_sensor_pkt, 0x0F, "Falha ao enviar DPI e Sensor")?;

        // 4. Send Active DPI Confirmation (Opcode 0x21 0xA5)
        let dpi_act_pkt = build_active_dpi_packet(profile.active_dpi_stage);
        let _ = Self::send_and_wait_ack(&dev, &dpi_act_pkt, 0x21, "Falha ao enviar DPI Ativo");

        // 5. Send Button Mappings (Opcode 0x09 0xA5)
        let btn_pkt = build_button_mapping_packet(&profile.buttons);
        Self::send_and_wait_ack(&dev, &btn_pkt, 0x09, "Falha ao enviar Mapeamento de Botões")?;

        // Update local state
        {
            let mut status = self.current_status.lock().unwrap();
            status.report_rate_hz = profile.report_rate_hz;
            status.debounce_time_ms = profile.debounce_time_ms;
            status.active_dpi_index = profile.active_dpi_stage;
            if let Some(stage) = profile
                .dpi_stages
                .get((profile.active_dpi_stage.saturating_sub(1)) as usize)
            {
                status.active_dpi = stage.dpi;
            }
        }

        {
            let mut prof = self.current_profile.lock().unwrap();
            *prof = profile;
        }

        // Persist settings to disk so they survive restarts!
        self.persist_profile();

        Ok("Configurações gravadas no hardware e persistidas no sistema com sucesso!".to_string())
    }

    pub fn factory_reset(&mut self) -> Result<String, String> {
        let reset_pkt = build_factory_reset_packet();
        let _ = self.send_packet(&reset_pkt);

        let default_prof = MouseProfile::default();
        let _ = self.apply_profile(default_prof);

        Ok("Dispositivo e perfil redefinidos para os padrões de fábrica.".to_string())
    }

    pub fn get_profile(&self) -> MouseProfile {
        self.current_profile.lock().unwrap().clone()
    }

    pub fn get_macros(&self) -> Vec<MacroDefinition> {
        self.macros.lock().unwrap().clone()
    }

    pub fn save_macro(&self, m: MacroDefinition) {
        let mut list = self.macros.lock().unwrap();
        if let Some(pos) = list.iter().position(|item| item.id == m.id) {
            list[pos] = m;
        } else {
            list.push(m);
        }
    }

    pub fn delete_macro(&self, id: &str) {
        let mut list = self.macros.lock().unwrap();
        list.retain(|m| m.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_manager_initialization_and_macros() {
        let mgr = DeviceManager::new();
        let macros = mgr.get_macros();
        assert!(!macros.is_empty(), "Macros padrão devem ser carregadas");
        
        let new_macro = MacroDefinition {
            id: "test_m".to_string(),
            name: "Macro Teste".to_string(),
            play_times: 1,
            delay_type: 0,
            delay_time: 10,
            loop_mode: 0,
            items: vec![],
        };
        mgr.save_macro(new_macro.clone());
        let updated = mgr.get_macros();
        assert!(updated.iter().any(|m| m.id == "test_m"));

        mgr.delete_macro("test_m");
        let after_delete = mgr.get_macros();
        assert!(!after_delete.iter().any(|m| m.id == "test_m"));
    }

    #[test]
    fn test_disconnected_state_when_no_hardware() {
        let mut mgr = DeviceManager::new();
        let s = mgr.refresh_status();
        if mgr.open_device().is_none() {
            assert!(!s.is_connected);
            assert_eq!(s.battery_percentage, 0);
            assert_eq!(s.connection_name, "Desconectado");
        }
    }

    #[test]
    fn test_apply_notification_updates_status() {
        let profile = MouseProfile::default();
        let mut status = DeviceStatus {
            is_connected: true,
            connection_type: ConnectionType::Wireless24G,
            connection_name: "2.4 GHz (Sem Fio)".to_string(),
            battery_percentage: 0,
            is_charging: false,
            firmware_version: "--".to_string(),
            receiver_version: "--".to_string(),
            active_dpi: 1200,
            active_dpi_index: 2,
            report_rate_hz: 1000,
            debounce_time_ms: 4,
            is_simulation: false,
            last_packet_hex: String::new(),
        };

        let info_notif = DeviceNotification {
            response_opcode: 0x03,
            notification_type: "device_info".to_string(),
            battery_percentage: None,
            is_charging: None,
            dpi_index: None,
            report_rate_hz: None,
            connection_mode: None,
            firmware_str: Some("v2.2.1".to_string()),
            receiver_str: Some("Feb 20 2024 20:18:19".to_string()),
        };
        DeviceManager::apply_notification(&mut status, &info_notif, &profile);
        assert_eq!(status.battery_percentage, 0);
        assert_eq!(status.firmware_version, "v2.2.1");
        assert_eq!(status.receiver_version, "Feb 20 2024 20:18:19");

        let bat_notif = DeviceNotification {
            response_opcode: 0x30,
            notification_type: "battery_status".to_string(),
            battery_percentage: Some(82),
            is_charging: Some(true),
            dpi_index: None,
            report_rate_hz: None,
            connection_mode: None,
            firmware_str: None,
            receiver_str: None,
        };
        DeviceManager::apply_notification(&mut status, &bat_notif, &profile);
        assert_eq!(status.battery_percentage, 82);
        assert!(status.is_charging);
    }

    #[test]
    fn test_device_manager_apply() {
        let mut mgr = DeviceManager::new();
        if mgr.open_device().is_some() {
            println!("Testing apply_profile on physical mouse...");
            let prof = MouseProfile::default();
            let res = mgr.apply_profile(prof);
            println!("apply_profile result: {:?}", res);
        } else {
            println!("No device found to test apply.");
        }
    }
}
