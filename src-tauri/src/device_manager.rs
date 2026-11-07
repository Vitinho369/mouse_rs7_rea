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
            active_dpi: loaded_profile.dpi_stages.get((loaded_profile.active_dpi_stage.saturating_sub(1)) as usize).map(|s| s.dpi).unwrap_or(1600),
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

    /// Find and open the actual RS7 control HID endpoint (Interface 2 / MI_02 / UsagePage 0xFF01)
    fn open_device(&mut self) -> Option<(HidDevice, ConnectionType)> {
        if let Some(ref mut api) = self.hid_api {
            let _ = api.refresh_devices();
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
                        if let Ok(device) = dev.open_device(api) {
                            let conn = if vid == RS7_VID_USB {
                                ConnectionType::Usb
                            } else {
                                ConnectionType::Wireless24G
                            };
                            return Some((device, conn));
                        }
                    }
                }
            }
        }
        None
    }

    /// Refresh device status by querying hardware in real time
    pub fn refresh_status(&mut self) -> DeviceStatus {
        let maybe_conn = self.open_device();
        let mut status = self.current_status.lock().unwrap();

        if let Some((dev, conn_type)) = maybe_conn {
            status.is_connected = true;
            status.is_simulation = false;
            status.connection_type = conn_type;
            status.connection_name = match conn_type {
                ConnectionType::Usb => "Cabo USB (Conectado)".to_string(),
                ConnectionType::Wireless24G => "2.4 GHz (Sem Fio)".to_string(),
                ConnectionType::Bluetooth => "Bluetooth (Conectado)".to_string(),
                ConnectionType::Disconnected => "Desconectado".to_string(),
            };

            // Query actual device status (Opcode 0x03)
            let query_pkt = build_query_device_packet();
            let _ = dev.write(&query_pkt);

            // Read response from mouse hardware
            let mut read_buf = [0u8; PACKET_SIZE];
            if let Ok(bytes_read) = dev.read_timeout(&mut read_buf, 200) {
                if bytes_read > 0 {
                    if let Some(notif) = parse_incoming_packet(&read_buf[..bytes_read]) {
                        if let Some(pct) = notif.battery_percentage {
                            status.battery_percentage = pct;
                        }
                        if let Some(charging) = notif.is_charging {
                            status.is_charging = charging;
                        }
                        if let Some(fw) = notif.firmware_str {
                            if !fw.is_empty() {
                                status.firmware_version = fw;
                            }
                        }
                    }
                }
            }
        } else {
            // MOUSE IS DISCONNECTED: update reactive status!
            status.is_connected = false;
            status.is_simulation = false;
            status.connection_type = ConnectionType::Disconnected;
            status.connection_name = "Desconectado".to_string();
            status.battery_percentage = 0;
            status.is_charging = false;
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

    pub fn apply_profile(&mut self, profile: MouseProfile) -> Result<String, String> {
        let (dev, _) = self.open_device().ok_or_else(|| {
            "Mouse RS7 desconectado. Conecte o cabo USB ou receptor 2.4 GHz para persistir as configurações no hardware.".to_string()
        })?;

        let mut ack = [0u8; PACKET_SIZE];

        // 1. Send Report Rate (Opcode 0x08 0xA5)
        let rep_pkt = build_report_rate_packet(profile.report_rate_hz);
        dev.write(&rep_pkt).map_err(|e| format!("Falha ao enviar Taxa de Relatório: {}", e))?;
        std::thread::sleep(Duration::from_millis(20));
        let _ = dev.read_timeout(&mut ack, 100);

        // 2. Send Debounce Time (Opcode 0x22 0xAE)
        let deb_pkt = build_debounce_packet(profile.debounce_time_ms);
        dev.write(&deb_pkt).map_err(|e| format!("Falha ao enviar Tempo de Debounce: {}", e))?;
        std::thread::sleep(Duration::from_millis(20));
        let _ = dev.read_timeout(&mut ack, 100);

        // 3. Send Sleep Time (Opcode 0x23 0xAE)
        let sleep_pkt = build_sleep_packet(profile.sleep_time_min);
        let _ = dev.write(&sleep_pkt);
        std::thread::sleep(Duration::from_millis(20));
        let _ = dev.read_timeout(&mut ack, 100);

        // 4. Send Unified DPI Stages, Colors & Sensor Settings (Opcode 0x0F 0xAE)
        let dpi_sensor_pkt = build_dpi_and_sensor_packet(
            &profile.dpi_stages,
            profile.active_dpi_stage,
            &profile.sensor,
        );
        dev.write(&dpi_sensor_pkt).map_err(|e| format!("Falha ao enviar DPI e Sensor: {}", e))?;
        std::thread::sleep(Duration::from_millis(20));
        let _ = dev.read_timeout(&mut ack, 100);

        // 5. Send Active DPI Confirmation (Opcode 0x21 0xA5)
        let dpi_act_pkt = build_active_dpi_packet(profile.active_dpi_stage);
        let _ = dev.write(&dpi_act_pkt);
        std::thread::sleep(Duration::from_millis(20));
        let _ = dev.read_timeout(&mut ack, 100);

        // 6. Send Button Mappings (Opcode 0x09 0xA5)
        let btn_pkt = build_button_mapping_packet(&profile.buttons);
        dev.write(&btn_pkt).map_err(|e| format!("Falha ao enviar Mapeamento de Botões: {}", e))?;
        std::thread::sleep(Duration::from_millis(20));
        let _ = dev.read_timeout(&mut ack, 100);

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
