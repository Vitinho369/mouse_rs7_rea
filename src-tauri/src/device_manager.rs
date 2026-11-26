use crate::protocol::*;
use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const BATTERY_WINDOW_SIZE: usize = 5;
const BATTERY_CONFIRM_SMALL: u8 = 2;
const BATTERY_CONFIRM_LARGE: u8 = 5;

#[derive(Debug, Default)]
pub(crate) struct BatterySmoother {
    stable_pct: Option<u8>,
    samples: VecDeque<u8>,
    candidate_pct: Option<u8>,
    candidate_streak: u8,
    zero_streak: u8,
    last_charging: Option<bool>,
}

impl BatterySmoother {
    pub(crate) fn reset(&mut self) {
        self.stable_pct = None;
        self.samples.clear();
        self.candidate_pct = None;
        self.candidate_streak = 0;
        self.zero_streak = 0;
        self.last_charging = None;
    }

    pub(crate) fn on_charging_state(&mut self, charging: bool) {
        if let Some(prev) = self.last_charging {
            if prev != charging {
                // Keep stable_pct so UI does not flash, but clear transition hysteresis window
                self.samples.clear();
                self.candidate_pct = None;
                self.candidate_streak = 0;
            }
        }
        self.last_charging = Some(charging);
    }

    pub(crate) fn seed_initial(&mut self, samples: &[u8]) -> Option<u8> {
        let valid: Vec<u8> = samples.iter().copied().map(|p| p.min(100)).filter(|&p| p > 0).collect();
        if valid.is_empty() {
            return samples.last().map(|&p| self.record(p));
        }
        let mut sorted = valid;
        sorted.sort_unstable();
        let initial = sorted[sorted.len() / 2];
        self.stable_pct = Some(initial);
        self.samples.clear();
        self.samples.push_back(initial);
        self.candidate_pct = None;
        self.candidate_streak = 0;
        self.zero_streak = 0;
        Some(initial)
    }

    pub(crate) fn record(&mut self, raw_pct: u8) -> u8 {
        let pct = raw_pct.min(100);

        let Some(current) = self.stable_pct else {
            if pct == 0 {
                self.zero_streak = self.zero_streak.saturating_add(1);
                if self.zero_streak >= 2 {
                    self.stable_pct = Some(0);
                    self.samples.clear();
                    self.samples.push_back(0);
                }
                return 0;
            }
            self.zero_streak = 0;
            self.stable_pct = Some(pct);
            self.samples.clear();
            self.samples.push_back(pct);
            return pct;
        };

        if self.samples.len() >= BATTERY_WINDOW_SIZE {
            self.samples.pop_front();
        }
        self.samples.push_back(pct);

        let mut sorted: Vec<u8> = self.samples.iter().copied().collect();
        sorted.sort_unstable();
        let median = if sorted.len() % 2 == 1 {
            sorted[sorted.len() / 2]
        } else {
            let lo = sorted[sorted.len() / 2 - 1];
            let hi = sorted[sorted.len() / 2];
            if lo.abs_diff(current) <= hi.abs_diff(current) {
                lo
            } else {
                hi
            }
        };

        if pct == current || median == current {
            self.candidate_pct = None;
            self.candidate_streak = 0;
            return current;
        }

        if self.candidate_pct == Some(median) {
            self.candidate_streak = self.candidate_streak.saturating_add(1);
        } else {
            self.candidate_pct = Some(median);
            self.candidate_streak = 1;
        }

        let required = if median.abs_diff(current) > 5 {
            BATTERY_CONFIRM_LARGE
        } else {
            BATTERY_CONFIRM_SMALL
        };

        if self.candidate_streak >= required {
            self.stable_pct = Some(median);
            self.candidate_pct = None;
            self.candidate_streak = 0;
            median
        } else {
            current
        }
    }
}

fn default_true() -> bool {
    true
}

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
    #[serde(default = "default_true")]
    pub can_configure: bool,
    #[serde(default = "default_true")]
    pub battery_supported: bool,
}

struct DetectedDevice {
    device: Option<HidDevice>,
    connection_type: ConnectionType,
    has_vendor_ctrl: bool,
}

pub struct DeviceManager {
    hid_api: Option<HidApi>,
    current_status: Arc<Mutex<DeviceStatus>>,
    current_profile: Arc<Mutex<MouseProfile>>,
    macros: Arc<Mutex<Vec<MacroDefinition>>>,
    config_file_path: PathBuf,
    battery_smoother: BatterySmoother,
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
            can_configure: false,
            battery_supported: false,
        };

        let mut mgr = Self {
            hid_api,
            current_status: Arc::new(Mutex::new(initial_status)),
            current_profile: Arc::new(Mutex::new(loaded_profile)),
            macros: Arc::new(Mutex::new(Self::default_macros())),
            config_file_path,
            battery_smoother: BatterySmoother::default(),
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

    /// Find and detect the active RS7 connection across USB (`A8A4:2255`),
    /// Bluetooth LE (`2717:32B0`), and 2.4 GHz wireless (`A8A5:2255`).
    /// Priority: wired USB > active Bluetooth > 2.4 GHz receiver (since the 2.4G dongle
    /// remains enumerated in Windows even when the mouse switch is set to Bluetooth).
    fn detect_device(&mut self) -> Option<DetectedDevice> {
        if let Some(ref mut api) = self.hid_api {
            let _ = api.refresh_devices();
            let mut usb_candidate = None;
            let mut bt_ctrl_candidate = None;
            let mut bt_hid_consumer = None;
            let mut bt_hid_fallback = None;
            let mut wireless_candidate = None;

            for dev in api.device_list() {
                let vid = dev.vendor_id();
                let pid = dev.product_id();
                let iface = dev.interface_number();
                let page = dev.usage_page();
                let path = dev.path().to_string_lossy();

                match classify_hid_candidate(vid, pid, iface, page, &path) {
                    Some(HidCandidateKind::UsbControl) if usb_candidate.is_none() => {
                        usb_candidate = Some(dev);
                    }
                    Some(HidCandidateKind::BluetoothControl) if bt_ctrl_candidate.is_none() => {
                        bt_ctrl_candidate = Some(dev);
                    }
                    Some(HidCandidateKind::BluetoothHidOnly) => {
                        if page == 0x000C && bt_hid_consumer.is_none() {
                            bt_hid_consumer = Some(dev);
                        } else if bt_hid_fallback.is_none() {
                            bt_hid_fallback = Some(dev);
                        }
                    }
                    Some(HidCandidateKind::WirelessControl) if wireless_candidate.is_none() => {
                        wireless_candidate = Some(dev);
                    }
                    _ => {}
                }
            }

            if let Some(dev) = usb_candidate {
                if let Ok(device) = dev.open_device(api) {
                    return Some(DetectedDevice {
                        device: Some(device),
                        connection_type: ConnectionType::Usb,
                        has_vendor_ctrl: true,
                    });
                }
            }
            if let Some(dev) = bt_ctrl_candidate {
                if let Ok(device) = dev.open_device(api) {
                    return Some(DetectedDevice {
                        device: Some(device),
                        connection_type: ConnectionType::Bluetooth,
                        has_vendor_ctrl: true,
                    });
                }
            }
            if let Some(dev) = bt_hid_consumer.or(bt_hid_fallback) {
                let opened = dev.open_device(api).ok();
                return Some(DetectedDevice {
                    device: opened,
                    connection_type: ConnectionType::Bluetooth,
                    has_vendor_ctrl: false,
                });
            }
            if let Some(dev) = wireless_candidate {
                if let Ok(device) = dev.open_device(api) {
                    return Some(DetectedDevice {
                        device: Some(device),
                        connection_type: ConnectionType::Wireless24G,
                        has_vendor_ctrl: true,
                    });
                }
            }
        }
        None
    }

    fn require_control_device(&mut self) -> Result<HidDevice, String> {
        match self.detect_device() {
            Some(det) if det.has_vendor_ctrl => {
                det.device.ok_or_else(|| {
                    "Falha ao abrir a interface HID de controle do Mouse RS7.".to_string()
                })
            }
            Some(det) if det.connection_type == ConnectionType::Bluetooth => Err(
                "Mouse conectado via Bluetooth (modo HID padrão). O firmware Bluetooth do RS7 não expõe a interface de configuração (MI_02); conecte via Cabo USB ou receptor 2.4 GHz para gravar DPI, botões e macros."
                    .to_string(),
            ),
            _ => Err(
                "Mouse RS7 desconectado. Conecte o cabo USB ou receptor 2.4 GHz para persistir as configurações no hardware."
                    .to_string(),
            ),
        }
    }

    fn apply_notification(
        status: &mut DeviceStatus,
        notif: &DeviceNotification,
        profile: &MouseProfile,
        mut smoother: Option<&mut BatterySmoother>,
    ) {
        if let Some(charging) = notif.is_charging {
            status.is_charging = charging;
            if let Some(ref mut s) = smoother {
                s.on_charging_state(charging);
            }
        }
        if let Some(pct) = notif.battery_percentage {
            status.battery_percentage = match smoother {
                Some(ref mut s) => s.record(pct),
                None => pct,
            };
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
        mut smoother: Option<&mut BatterySmoother>,
    ) -> Option<u8> {
        let mut read_buf = [0u8; PACKET_SIZE];
        let mut received_pct = None;
        for _ in 0..5 {
            match dev.read_timeout(&mut read_buf, timeout_ms) {
                Ok(bytes_read) if bytes_read > 0 => {
                    if let Some(notif) = parse_incoming_packet(&read_buf[..bytes_read]) {
                        // Ignore stale queued 0x30 battery responses during pre-query drains
                        if expected_opcode.is_none() && notif.response_opcode == 0x30 {
                            continue;
                        }
                        if notif.response_opcode == 0x30 {
                            received_pct = notif.battery_percentage;
                        }
                        let matched = expected_opcode == Some(notif.response_opcode);
                        Self::apply_notification(status, &notif, profile, smoother.as_deref_mut());
                        if matched {
                            break;
                        }
                    }
                }
                _ => break,
            }
        }
        received_pct
    }

    /// Refresh device status by querying hardware in real time
    pub fn refresh_status(&mut self) -> DeviceStatus {
        let maybe_conn = self.detect_device();
        let profile = self.current_profile.lock().unwrap().clone();
        let mut status = self.current_status.lock().unwrap();

        if let Some(det) = maybe_conn {
            let conn_type = det.connection_type;
            let newly_connected = !status.is_connected || status.connection_type != conn_type;
            if newly_connected {
                self.battery_smoother.reset();
            }
            status.is_connected = true;
            status.is_simulation = false;
            status.connection_type = conn_type;
            status.connection_name = match conn_type {
                ConnectionType::Usb => "Cabo USB (Conectado)".to_string(),
                ConnectionType::Wireless24G => "2.4 GHz (Sem Fio)".to_string(),
                ConnectionType::Bluetooth => "Bluetooth (Conectado)".to_string(),
                ConnectionType::Disconnected => "Desconectado".to_string(),
            };
            status.can_configure = det.has_vendor_ctrl;

            if det.has_vendor_ctrl {
                if let Some(dev) = det.device {
                    status.battery_supported = true;

                    // Process any queued asynchronous notifications (excluding stale 0x30 replies)
                    Self::drain_and_read_until(
                        &dev,
                        None,
                        10,
                        &mut status,
                        &profile,
                        Some(&mut self.battery_smoother),
                    );

                    // Query firmware/device info (Opcode 0x03) on connect or if missing
                    if newly_connected || status.firmware_version == "--" || status.firmware_version == "BLE HID" {
                        let info_pkt = build_query_device_packet();
                        if dev.write(&info_pkt).is_ok() {
                            Self::drain_and_read_until(
                                &dev,
                                Some(0x03),
                                200,
                                &mut status,
                                &profile,
                                Some(&mut self.battery_smoother),
                            );
                        }
                    }

                    // Query real battery percentage & charging status (Opcode 0x30 0xA5)
                    let bat_pkt = build_query_battery_packet();
                    if newly_connected {
                        // On initial connect/wakeup, collect 2-3 quick samples to avoid latching an initial voltage sag
                        let mut init_samples = Vec::with_capacity(3);
                        for i in 0..3 {
                            if i > 0 {
                                std::thread::sleep(Duration::from_millis(35));
                            }
                            if dev.write(&bat_pkt).is_ok() {
                                if let Some(pct) = Self::drain_and_read_until(
                                    &dev,
                                    Some(0x30),
                                    250,
                                    &mut status,
                                    &profile,
                                    None,
                                ) {
                                    init_samples.push(pct);
                                }
                            }
                            if init_samples.len() >= 2 && init_samples[0] == init_samples[1] {
                                break;
                            }
                        }
                        if let Some(settled) = self.battery_smoother.seed_initial(&init_samples) {
                            status.battery_percentage = settled;
                        }
                    } else if dev.write(&bat_pkt).is_ok() {
                        Self::drain_and_read_until(
                            &dev,
                            Some(0x30),
                            250,
                            &mut status,
                            &profile,
                            Some(&mut self.battery_smoother),
                        );
                    }
                }
            } else {
                // Standard BLE HID mode (2717:32B0): active Bluetooth mouse without MI_02 vendor endpoint
                self.battery_smoother.reset();
                status.battery_supported = false;
                status.battery_percentage = 0;
                status.is_charging = false;
                status.firmware_version = "BLE HID".to_string();
                status.receiver_version = "Bluetooth LE (2717:32B0)".to_string();
            }
        } else {
            // MOUSE IS DISCONNECTED: update reactive status!
            self.battery_smoother.reset();
            status.is_connected = false;
            status.is_simulation = false;
            status.connection_type = ConnectionType::Disconnected;
            status.connection_name = "Desconectado".to_string();
            status.battery_percentage = 0;
            status.is_charging = false;
            status.firmware_version = "--".to_string();
            status.receiver_version = "--".to_string();
            status.can_configure = false;
            status.battery_supported = false;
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

        let dev = self.require_control_device()?;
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
        let dev = self.require_control_device()?;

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
        if mgr.detect_device().is_none() {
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
            can_configure: true,
            battery_supported: true,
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
        DeviceManager::apply_notification(&mut status, &info_notif, &profile, None);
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
        DeviceManager::apply_notification(&mut status, &bat_notif, &profile, None);
        assert_eq!(status.battery_percentage, 82);
        assert!(status.is_charging);
    }

    #[test]
    fn test_battery_smoother_ignores_transient_drops_and_tracks_real_changes() {
        let mut smoother = BatterySmoother::default();
        // Initial connection startup consensus avoids transient 80% wakeup sag
        assert_eq!(smoother.seed_initial(&[80, 100, 100]), Some(100));

        // Brief dips (100 -> 80 -> 80 -> 80 -> 100) must not flicker the displayed 100%
        for sample in [80, 80, 80, 80, 100, 100, 100] {
            assert_eq!(smoother.record(sample), 100);
        }

        // Gradual small discharge (100 -> 98) settles after small confirmation threshold
        for _ in 0..3 {
            smoother.record(98);
        }
        assert_eq!(smoother.record(98), 98);

        // Sustained large drop (98 -> 80) eventually updates once consistently confirmed
        let mut last = 98;
        for _ in 0..8 {
            last = smoother.record(80);
        }
        assert_eq!(last, 80);

        // Single initial 0% before a real reading does not latch 0%
        smoother.reset();
        assert_eq!(smoother.record(0), 0);
        assert_eq!(smoother.record(95), 95);
    }

    #[test]
    fn test_device_manager_apply() {
        let mut mgr = DeviceManager::new();
        if mgr.detect_device().is_some_and(|d| d.has_vendor_ctrl) {
            println!("Testing apply_profile on physical mouse...");
            let prof = MouseProfile::default();
            let res = mgr.apply_profile(prof);
            println!("apply_profile result: {:?}", res);
        } else {
            println!("No configurable device found to test apply.");
        }
    }
}
