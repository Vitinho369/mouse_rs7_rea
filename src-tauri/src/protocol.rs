use serde::{Deserialize, Serialize};

pub const RS7_VID_USB: u16 = 0xA8A4;
pub const RS7_VID_24G: u16 = 0xA8A5;
pub const RS7_PID: u16 = 0x2255;
pub const RS7_VID_BT: u16 = 0x2717;
pub const RS7_PID_BT: u16 = 0x32B0;
pub const RS7_INTERFACE_MI: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HidCandidateKind {
    UsbControl,
    WirelessControl,
    BluetoothControl,
    BluetoothHidOnly,
}

/// Classify a HID interface candidate belonging to the SMAILWOLF RS7 mouse
/// across USB (`A8A4:2255`), 2.4 GHz (`A8A5:2255`), and Bluetooth LE (`2717:32B0`).
pub fn classify_hid_candidate(
    vid: u16,
    pid: u16,
    iface: i32,
    page: u16,
    path: &str,
) -> Option<HidCandidateKind> {
    let path_upper = path.to_uppercase();
    let is_control_endpoint =
        iface == RS7_INTERFACE_MI || page == 0xFF01 || path_upper.contains("MI_02");
    let is_bt_transport = (vid == RS7_VID_BT && pid == RS7_PID_BT)
        || ((vid == RS7_VID_USB || vid == RS7_VID_24G)
            && pid == RS7_PID
            && (path_upper.contains("BTHLE") || path_upper.contains("00001812")));

    if is_bt_transport {
        if is_control_endpoint && page != 0x0001 && page != 0x000C {
            Some(HidCandidateKind::BluetoothControl)
        } else {
            Some(HidCandidateKind::BluetoothHidOnly)
        }
    } else if (vid == RS7_VID_USB || vid == RS7_VID_24G) && pid == RS7_PID {
        if is_control_endpoint && page != 0x0001 && page != 0x000C {
            if vid == RS7_VID_USB {
                Some(HidCandidateKind::UsbControl)
            } else {
                Some(HidCandidateKind::WirelessControl)
            }
        } else {
            None
        }
    } else {
        None
    }
}

pub const PACKET_SIZE: usize = 65;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionType {
    Usb,
    Wireless24G,
    Bluetooth,
    Disconnected,
}

impl ConnectionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ConnectionType::Usb => "Cabo USB",
            ConnectionType::Wireless24G => "2.4 GHz",
            ConnectionType::Bluetooth => "Bluetooth",
            ConnectionType::Disconnected => "Desconectado",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpiStage {
    pub index: u8,
    pub dpi: u32,
    pub color: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ButtonConfig {
    pub id: u8,
    pub name: String,
    pub action_type: u8,
    pub action_code: u16,
    #[serde(default)]
    pub extra_code: u16,
    #[serde(default)]
    pub macro_id: Option<String>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorConfig {
    pub lod_high: bool,
    pub ripple_control: bool,
    pub angle_snap: bool,
    pub motion_sync: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroItem {
    pub index: u32,
    pub item_type: u8,
    pub value: u32,
    pub timestamp: u32,
    pub desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroDefinition {
    pub id: String,
    pub name: String,
    pub play_times: u32,
    pub delay_type: u8,
    pub delay_time: u32,
    pub loop_mode: u8,
    pub items: Vec<MacroItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouseProfile {
    pub name: String,
    pub debounce_time_ms: u8,
    pub report_rate_hz: u32,
    pub active_dpi_stage: u8,
    pub dpi_stages: Vec<DpiStage>,
    pub buttons: Vec<ButtonConfig>,
    pub sensor: SensorConfig,
    pub sleep_time_min: u8,
}

impl Default for MouseProfile {
    fn default() -> Self {
        Self {
            name: "Perfil Padrão".to_string(),
            debounce_time_ms: 4,
            report_rate_hz: 1000,
            active_dpi_stage: 2,
            dpi_stages: vec![
                DpiStage { index: 1, dpi: 400, color: "#FF0000".to_string(), enabled: true },
                DpiStage { index: 2, dpi: 1200, color: "#0000FF".to_string(), enabled: true },
                DpiStage { index: 3, dpi: 4800, color: "#00FF00".to_string(), enabled: true },
                DpiStage { index: 4, dpi: 9600, color: "#FFFF00".to_string(), enabled: true },
                DpiStage { index: 5, dpi: 18000, color: "#00FFFF".to_string(), enabled: true },
                DpiStage { index: 6, dpi: 24000, color: "#FF00FF".to_string(), enabled: true },
            ],
            buttons: vec![
                ButtonConfig { id: 1, name: "Botão 1".to_string(), action_type: 1, action_code: 0x0120, extra_code: 0, macro_id: None, description: "Clique Esquerdo".to_string() },
                ButtonConfig { id: 2, name: "Botão 2".to_string(), action_type: 1, action_code: 0x0220, extra_code: 0, macro_id: None, description: "Clique Direito".to_string() },
                ButtonConfig { id: 3, name: "Botão 3".to_string(), action_type: 1, action_code: 0x0420, extra_code: 0, macro_id: None, description: "Clique Central".to_string() },
                ButtonConfig { id: 4, name: "Botão 4".to_string(), action_type: 1, action_code: 0x1020, extra_code: 0, macro_id: None, description: "Avançar".to_string() },
                ButtonConfig { id: 5, name: "Botão 5".to_string(), action_type: 1, action_code: 0x0820, extra_code: 0, macro_id: None, description: "Voltar".to_string() },
                ButtonConfig { id: 6, name: "Botão 6".to_string(), action_type: 2, action_code: 0x5521, extra_code: 0, macro_id: None, description: "Ciclar DPI".to_string() },
                ButtonConfig { id: 7, name: "Botão 7".to_string(), action_type: 2, action_code: 0x3821, extra_code: 0x0100, macro_id: None, description: "Rolar para Cima (Scroll Up)".to_string() },
                ButtonConfig { id: 8, name: "Botão 8".to_string(), action_type: 2, action_code: 0x3821, extra_code: 0xFF00, macro_id: None, description: "Rolar para Baixo (Scroll Down)".to_string() },
            ],
            sensor: SensorConfig {
                lod_high: false,
                ripple_control: false,
                angle_snap: false,
                motion_sync: true,
            },
            sleep_time_min: 5,
        }
    }
}

pub fn calculate_checksum(packet: &[u8]) -> u8 {
    let mut sum: u32 = 0;
    for &b in &packet[5..PACKET_SIZE] {
        sum = sum.wrapping_add(b as u32);
    }
    (sum & 0xFF) as u8
}

pub fn finalize_packet(packet: &mut [u8; PACKET_SIZE]) {
    packet[0] = 0x00; // Report ID
    packet[1] = 0x55; // Magic Byte
    let chk = calculate_checksum(packet);
    packet[4] = chk;
}

pub fn report_rate_to_code(rate_hz: u32) -> u8 {
    match rate_hz {
        125 => 1,
        250 => 2,
        500 => 3,
        1000 => 4,
        2000 => 5,
        4000 => 6,
        8000 => 7,
        _ => 4,
    }
}

#[allow(dead_code)]
pub fn build_report_rate_packet(rate_hz: u32) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x08;
    p[3] = 0xA5;
    p[5] = 0x20;
    p[6] = 0x00;
    p[7] = 0x00;
    p[8] = report_rate_to_code(rate_hz);
    finalize_packet(&mut p);
    p
}

pub fn build_debounce_packet(debounce_ms: u8) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x22;
    p[3] = 0xAE;
    p[5] = 0x03;
    p[6] = 0x00;
    p[7] = 0x00;
    p[8] = debounce_ms.clamp(0, 20);
    finalize_packet(&mut p);
    p
}

pub fn build_sleep_packet(sleep_min: u8) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x23;
    p[3] = 0xAE;
    p[5] = 0x03;
    p[6] = 0x00;
    p[7] = 0x00;
    p[8] = sleep_min.clamp(1, 30);
    finalize_packet(&mut p);
    p
}

pub fn build_full_dpi_and_sensor_packet(profile: &MouseProfile) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x0F;
    p[3] = 0xAE;
    p[5] = 0x2E; // Block length: 46 bytes (0x2E)
    p[6] = 0x00;
    p[7] = 0x00;

    // Profile index (0-based for slot 0) + light_mode + report_rate
    p[8] = 0x00;
    p[9] = 0x00;
    p[10] = 0x00;
    p[11] = report_rate_to_code(profile.report_rate_hz);
    p[12] = 0x06; // Total DPI stages = 6
    p[13] = profile.active_dpi_stage.clamp(1, 6); // 1-based active stage (1..=6)

    // Default DPI values if stages are empty
    let default_dpis: [u16; 6] = [400, 1200, 4800, 9600, 18000, 24000];
    let default_colors: [(u8, u8, u8); 6] = [
        (255, 0, 0),     // Red
        (0, 0, 255),     // Blue
        (0, 255, 0),     // Green
        (255, 255, 0),   // Yellow
        (0, 255, 255),   // Cyan
        (255, 0, 255),   // Magenta
    ];

    // Bytes 14..25: 6 raw 16-bit little-endian DPI values (50..=26000)
    for i in 0..6 {
        let dpi_val: u16 = if let Some(st) = profile.dpi_stages.get(i) {
            st.dpi.clamp(50, 26000) as u16
        } else {
            default_dpis[i]
        };
        let offset = 14 + (i * 2);
        p[offset] = (dpi_val & 0xFF) as u8;
        p[offset + 1] = ((dpi_val >> 8) & 0xFF) as u8;
    }

    // Bytes 26..43: 6 RGB Colors (3 bytes per stage: R, G, B)
    for i in 0..6 {
        let (r, g, b) = if let Some(st) = profile.dpi_stages.get(i) {
            parse_hex_color(&st.color)
        } else {
            default_colors[i]
        };
        let offset = 26 + (i * 3);
        p[offset] = r;
        p[offset + 1] = g;
        p[offset + 2] = b;
    }

    // Bytes 49..53: Sensor & timing fields matching DeviceDriver.exe 0x0F AE layout
    p[49] = if profile.sensor.lod_high { 2 } else { 1 };
    p[50] = 0x00;
    p[51] = (if profile.sensor.motion_sync { 0x10 } else { 0 })
        | (if profile.sensor.angle_snap { 0x01 } else { 0 })
        | (if profile.sensor.ripple_control { 0x20 } else { 0 });
    p[52] = profile.debounce_time_ms.clamp(0, 20);
    p[53] = profile.sleep_time_min.clamp(1, 30);

    finalize_packet(&mut p);
    p
}

pub fn build_dpi_and_sensor_packet(
    stages: &[DpiStage],
    active_stage: u8,
    sensor: &SensorConfig,
) -> [u8; PACKET_SIZE] {
    let mut profile = MouseProfile::default();
    profile.dpi_stages = stages.to_vec();
    profile.active_dpi_stage = active_stage;
    profile.sensor = sensor.clone();
    build_full_dpi_and_sensor_packet(&profile)
}

pub fn build_active_dpi_packet(active_stage: u8) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x21;
    p[3] = 0xA5;
    p[5] = 0x03;
    p[6] = 0x00;
    p[7] = 0x00;
    p[8] = 0x00; // Profile index 0
    p[11] = active_stage.clamp(1, 6); // 1-based active DPI stage
    finalize_packet(&mut p);
    p
}

#[allow(dead_code)]
pub fn build_dpi_packet(stages: &[DpiStage], active_stage: u8) -> [u8; PACKET_SIZE] {
    let dummy_sensor = SensorConfig {
        lod_high: false,
        ripple_control: false,
        angle_snap: false,
        motion_sync: true,
    };
    build_dpi_and_sensor_packet(stages, active_stage, &dummy_sensor)
}

/// Convert a ButtonConfig into the 4-byte hardware payload `[b0, b1, b2, b3]`
/// matching DeviceDriver.exe's `0x09 0xA5` button mapping table.
pub fn button_to_hw_bytes(btn: &ButtonConfig) -> [u8; 4] {
    // Map legacy 16-bit codes from older profiles / XML files to real RS7 hardware 4-byte codes
    match (btn.action_code, btn.extra_code) {
        (0x0120, 0) | (0x2001, 0) => [0x20, 0x01, 0x00, 0x00], // Left Click
        (0x0220, 0) | (0x2002, 0) => [0x20, 0x02, 0x00, 0x00], // Right Click
        (0x0420, 0) | (0x2004, 0) => [0x20, 0x04, 0x00, 0x00], // Middle Click
        (0x0820, 0) | (0x2008, 0) => [0x20, 0x08, 0x00, 0x00], // Backward (XButton1)
        (0x1020, 0) | (0x2010, 0) => [0x20, 0x10, 0x00, 0x00], // Forward (XButton2)
        (0x2020, 0) => [0x20, 0x01, 0x02, 0x00],               // Legacy Double Click
        (0x5521, 0) | (0x2155, 0) => [0x21, 0x55, 0x00, 0x00], // DPI Loop
        (0x0121, 0) => [0xF0, 0x01, 0x01, 0x00],               // Legacy DPI +
        (0x0221, 0) => [0xF0, 0x01, 0x02, 0x00],               // Legacy DPI -
        (0x0321, 0) => [0xF0, 0x02, 0x03, 0x00],               // Legacy Report Rate Loop
        (0xAA21, 0) | (0x21AA, 0) => [0x21, 0xAA, 0x00, 0x00], // RGB / Lighting Cycle
        (0x0421, 0) | (0x6121, 0) | (0x2161, 0) => [0x21, 0x61, 0x00, 0x00], // Fire Key
        (0x0521, 0) | (0x6221, 0) | (0x2162, 0) => [0x21, 0x62, 0x00, 0x00], // Aim / Sniper Key
        (0x0124, 0) => [0x30, 0xE9, 0x00, 0x00],               // Volume Up
        (0x0224, 0) => [0x30, 0xEA, 0x00, 0x00],               // Volume Down
        (0x0324, 0) => [0x30, 0xE2, 0x00, 0x00],               // Mute
        (0x0424, 0) => [0x30, 0xCD, 0x00, 0x00],               // Play / Pause
        (0x0524, 0) => [0x30, 0xB5, 0x00, 0x00],               // Next Track
        (0x0624, 0) => [0x30, 0xB6, 0x00, 0x00],               // Prev Track
        (0x0000, 0) => [0x00, 0x00, 0x00, 0x00],               // Disabled
        (code, extra) => {
            // Standard LE pair in `action_code` (low byte = b0, high byte = b1) + `extra_code` (high byte = b2, low byte = b3)
            let lo = (code & 0xFF) as u8;
            let hi = ((code >> 8) & 0xFF) as u8;
            let (b0, b1) = if lo == 0x20 || lo == 0x21 || lo == 0x30 || lo == 0x10 || lo == 0x50 || lo == 0x70 || lo == 0xF0 {
                (lo, hi)
            } else {
                (hi, lo)
            };
            let b2 = ((extra >> 8) & 0xFF) as u8;
            let b3 = (extra & 0xFF) as u8;
            [b0, b1, b2, b3]
        }
    }
}

pub fn build_button_mapping_packet(buttons: &[ButtonConfig]) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x09;
    p[3] = 0xA5;
    p[5] = 0x20; // 32 bytes (8 buttons x 4 bytes)
    p[6] = 0x00;
    p[7] = 0x00;
    p[8] = 0x00; // Profile slot 0

    let default_bytes: [[u8; 4]; 8] = [
        [0x20, 0x01, 0x00, 0x00], // Slot 0 (Button 1): Left Click
        [0x20, 0x02, 0x00, 0x00], // Slot 1 (Button 2): Right Click
        [0x20, 0x04, 0x00, 0x00], // Slot 2 (Button 3): Middle Click
        [0x20, 0x08, 0x00, 0x00], // Slot 3 (Button 5): Backward (rear side button)
        [0x20, 0x10, 0x00, 0x00], // Slot 4 (Button 4): Forward (front side button)
        [0x21, 0x55, 0x00, 0x00], // Slot 5 (Button 6): DPI Loop
        [0x21, 0x38, 0xFF, 0x00], // Slot 6 (Button 8): Scroll Down
        [0x21, 0x38, 0x01, 0x00], // Slot 7 (Button 7): Scroll Up
    ];

    // Hardware mapping on RS7:
    // - Slots 3/4 correspond to rear (Button 5) and front (Button 4) side buttons
    // - Slots 6/7 correspond to physical Scroll Down (Button 8) and Scroll Up (Button 7)
    let slot_to_btn_id: [u8; 8] = [1, 2, 3, 5, 4, 6, 8, 7];

    for (slot_idx, &btn_id) in slot_to_btn_id.iter().enumerate() {
        let offset = 9 + (slot_idx * 4);
        if offset + 3 < PACKET_SIZE {
            let btn_bytes = if let Some(btn) = buttons.iter().find(|b| b.id == btn_id).or_else(|| buttons.get((btn_id - 1) as usize)) {
                button_to_hw_bytes(btn)
            } else {
                default_bytes[slot_idx]
            };
            p[offset..offset + 4].copy_from_slice(&btn_bytes);
        }
    }

    finalize_packet(&mut p);
    p
}

#[allow(dead_code)]
pub fn build_sensor_packet(sensor: &SensorConfig) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x0F;
    p[3] = 0xAE;
    p[5] = 0x2E;
    p[6] = 0x00;
    p[7] = 0x00;
    p[8] = if sensor.lod_high { 2 } else { 1 };
    p[9] = if sensor.ripple_control { 1 } else { 0 };
    p[10] = if sensor.angle_snap { 1 } else { 0 };
    p[11] = if sensor.motion_sync { 1 } else { 0 };
    finalize_packet(&mut p);
    p
}

/// Query command to read device info and firmware version (Opcode 0x03)
pub fn build_query_device_packet() -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x03;
    p[3] = 0x00;
    finalize_packet(&mut p);
    p
}

/// Query command to read battery percentage and charging status (Opcode 0x30 0xA5)
pub fn build_query_battery_packet() -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x30;
    p[3] = 0xA5;
    p[5] = 0x2E;
    finalize_packet(&mut p);
    p
}

pub fn build_factory_reset_packet() -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x55;
    p[3] = 0xAA;
    p[5] = 0x01;
    finalize_packet(&mut p);
    p
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceNotification {
    pub response_opcode: u8,
    pub notification_type: String,
    pub battery_percentage: Option<u8>,
    pub is_charging: Option<bool>,
    pub dpi_index: Option<u8>,
    pub report_rate_hz: Option<u32>,
    pub connection_mode: Option<ConnectionType>,
    pub firmware_str: Option<String>,
    pub receiver_str: Option<String>,
}

fn map_report_rate_code(code: u8) -> u32 {
    match code {
        1 => 125,
        2 => 250,
        3 => 500,
        4 => 1000,
        5 => 2000,
        6 => 4000,
        7 => 8000,
        _ => 1000,
    }
}

fn format_build_timestamp(bytes: &[u8]) -> Option<String> {
    let raw = String::from_utf8_lossy(bytes).trim_matches('\0').trim().to_string();
    if raw.is_empty() || !raw.is_ascii() {
        return None;
    }
    // Firmware embeds timestamps like "Feb 20 202420:18:19" (11-char date + 8-char time)
    if raw.len() == 19 && raw.as_bytes()[13] == b':' {
        Some(format!("{} {}", &raw[..11], &raw[11..]))
    } else {
        Some(raw)
    }
}

fn parse_notification_payload(opcode: u8, val1: u8, val2: u8) -> Option<DeviceNotification> {
    match opcode {
        0xD0 => {
            let battery_percentage = if val1 <= 100 { Some(val1) } else { None };
            let is_charging = if val2 != 0xFF { Some(val2 != 0) } else { None };
            if battery_percentage.is_none() && is_charging.is_none() {
                return None;
            }
            Some(DeviceNotification {
                response_opcode: 0xD0,
                notification_type: "battery".to_string(),
                battery_percentage,
                is_charging,
                dpi_index: None,
                report_rate_hz: None,
                connection_mode: None,
                firmware_str: None,
                receiver_str: None,
            })
        }
        0x10 => {
            if val1 == 0xFF {
                return None;
            }
            Some(DeviceNotification {
                response_opcode: 0x10,
                notification_type: "dpi".to_string(),
                battery_percentage: None,
                is_charging: None,
                dpi_index: Some(val1),
                report_rate_hz: None,
                connection_mode: None,
                firmware_str: None,
                receiver_str: None,
            })
        }
        0x11 => {
            if val1 == 0xFF {
                return None;
            }
            Some(DeviceNotification {
                response_opcode: 0x11,
                notification_type: "report_rate".to_string(),
                battery_percentage: None,
                is_charging: None,
                dpi_index: None,
                report_rate_hz: Some(map_report_rate_code(val1)),
                connection_mode: None,
                firmware_str: None,
                receiver_str: None,
            })
        }
        0x50 | 0x60 => {
            let mode = if val1 == 1 {
                ConnectionType::Usb
            } else if val1 == 2 {
                ConnectionType::Wireless24G
            } else {
                ConnectionType::Bluetooth
            };
            Some(DeviceNotification {
                response_opcode: opcode,
                notification_type: "connection".to_string(),
                battery_percentage: None,
                is_charging: None,
                dpi_index: None,
                report_rate_hz: None,
                connection_mode: Some(mode),
                firmware_str: None,
                receiver_str: None,
            })
        }
        _ => None,
    }
}

pub fn parse_incoming_packet(data: &[u8]) -> Option<DeviceNotification> {
    if data.len() < 4 {
        return None;
    }

    let slice = if data[0] == 0x00 && data.len() > 4 { &data[1..] } else { data };

    if slice.len() < 4 || (slice[0] != 0xAA && slice[0] != 0xFA) {
        return None;
    }

    let cmd_type = slice[1];
    match cmd_type {
        // Battery & charging status response: [AA, 30, A5, ..., pct@8, charging@9, ...]
        0x30 => {
            if slice.len() < 10 || slice[2] != 0xA5 {
                return None;
            }
            let raw_pct = slice[8];
            let raw_charging = slice[9];
            let battery_percentage = if raw_pct <= 100 { Some(raw_pct) } else { None };
            let is_charging = if raw_charging != 0xFF {
                Some(raw_charging != 0)
            } else {
                None
            };

            Some(DeviceNotification {
                response_opcode: 0x30,
                notification_type: "battery_status".to_string(),
                battery_percentage,
                is_charging,
                dpi_index: None,
                report_rate_hz: None,
                connection_mode: None,
                firmware_str: None,
                receiver_str: None,
            })
        }
        // Device identification & firmware version response: [AA, 03, 00, ...]
        // Note: bytes 3..4 (e.g. 0x2B, 0x38) are device metadata, NOT battery or charging.
        0x03 => {
            let fw = if slice.len() >= 26 && slice[23..26].iter().all(|b| b.is_ascii_digit()) {
                format!(
                    "v{}.{}.{}",
                    slice[23] as char, slice[24] as char, slice[25] as char
                )
            } else if slice.len() > 8 {
                let end = slice.len().min(26);
                String::from_utf8_lossy(&slice[8..end])
                    .trim_matches('\0')
                    .trim()
                    .to_string()
            } else {
                String::new()
            };

            let receiver_str = if slice.len() >= 64 {
                format_build_timestamp(&slice[45..64])
            } else {
                None
            };

            Some(DeviceNotification {
                response_opcode: 0x03,
                notification_type: "device_info".to_string(),
                battery_percentage: None,
                is_charging: None,
                dpi_index: None,
                report_rate_hz: None,
                connection_mode: None,
                firmware_str: if fw.is_empty() { None } else { Some(fw) },
                receiver_str,
            })
        }
        // Async HID notifications: [AA, FA, ..., type@8, val1@9, val2@10]
        0xFA => {
            if slice[2] == 0x38 && slice[3] == 0x38 {
                return None;
            }
            if slice.len() >= 11 {
                parse_notification_payload(slice[8], slice[9], slice[10])
            } else if slice.len() >= 5 {
                parse_notification_payload(slice[2], slice[3], slice[4])
            } else {
                None
            }
        }
        // Compact notification fallback
        0xD0 | 0x10 | 0x11 | 0x50 | 0x60 => {
            let val2 = if slice.len() > 4 { slice[4] } else { 0xFF };
            parse_notification_payload(cmd_type, slice[3], val2)
        }
        _ => None,
    }
}

fn parse_hex_color(hex: &str) -> (u8, u8, u8) {
    let clean = hex.trim_start_matches('#');
    if clean.len() >= 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(255);
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(255);
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(255);
        (r, g, b)
    } else {
        (255, 0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_query_battery_packet_format() {
        let pkt = build_query_battery_packet();
        assert_eq!(pkt[0], 0x00);
        assert_eq!(pkt[1], 0x55);
        assert_eq!(pkt[2], 0x30);
        assert_eq!(pkt[3], 0xA5);
        assert_eq!(pkt[4], 0x2E);
        assert_eq!(pkt[5], 0x2E);
    }

    #[test]
    fn test_parse_battery_query_response_discharging_and_charging() {
        let mut resp = [0u8; 64];
        resp[0] = 0xAA;
        resp[1] = 0x30;
        resp[2] = 0xA5;
        resp[3] = 0x2E;
        resp[4] = 0x0A;
        resp[8] = 0x64; // 100%
        resp[9] = 0x00; // Not charging

        let notif = parse_incoming_packet(&resp).expect("Should parse 0x30 response");
        assert_eq!(notif.response_opcode, 0x30);
        assert_eq!(notif.battery_percentage, Some(100));
        assert_eq!(notif.is_charging, Some(false));

        // Now simulate 45% charging with leading 0x00 Report ID
        let mut resp_with_id = [0u8; 65];
        resp_with_id[1] = 0xAA;
        resp_with_id[2] = 0x30;
        resp_with_id[3] = 0xA5;
        resp_with_id[9] = 45;
        resp_with_id[10] = 1;

        let notif2 = parse_incoming_packet(&resp_with_id).expect("Should parse 65-byte 0x30 response");
        assert_eq!(notif2.battery_percentage, Some(45));
        assert_eq!(notif2.is_charging, Some(true));

        // Sentinel 0xFF should not produce a bogus 100% reading
        resp[8] = 0xFF;
        resp[9] = 0xFF;
        let notif_invalid = parse_incoming_packet(&resp).expect("Should return struct with None fields");
        assert_eq!(notif_invalid.battery_percentage, None);
        assert_eq!(notif_invalid.is_charging, None);

        // Non-0xA5 0x30 packets should be ignored
        resp[2] = 0x00;
        resp[8] = 80;
        assert!(parse_incoming_packet(&resp).is_none());
    }

    #[test]
    fn test_parse_device_info_0x03_does_not_misread_battery() {
        let real_0x03: [u8; 64] = [
            0xAA, 0x03, 0x00, 0x2B, 0x38, 0x00, 0x00, 0x00,
            0x59, 0x4A, 0x58, 0x2E, 0x63, 0x6F, 0x2E, 0x6D,
            0x6F, 0x75, 0x73, 0x65, 0x32, 0x37, 0x31, 0x32,
            0x32, 0x31, 0x4E, 0x6F, 0x76, 0x20, 0x31, 0x32,
            0x20, 0x32, 0x30, 0x32, 0x35, 0x31, 0x38, 0x3A,
            0x34, 0x39, 0x3A, 0x32, 0x37, 0x46, 0x65, 0x62,
            0x20, 0x32, 0x30, 0x20, 0x32, 0x30, 0x32, 0x34,
            0x32, 0x30, 0x3A, 0x31, 0x38, 0x3A, 0x31, 0x39,
        ];
        let notif = parse_incoming_packet(&real_0x03).expect("Should parse 0x03 device info");
        assert_eq!(notif.response_opcode, 0x03);
        assert_eq!(notif.battery_percentage, None);
        assert_eq!(notif.is_charging, None);
        assert_eq!(notif.firmware_str.as_deref(), Some("v2.2.1"));
        assert_eq!(notif.receiver_str.as_deref(), Some("Feb 20 2024 20:18:19"));
    }

    #[test]
    fn test_parse_async_fa_battery_notification() {
        let mut pkt = [0u8; 64];
        pkt[0] = 0xAA;
        pkt[1] = 0xFA;
        pkt[8] = 0xD0;
        pkt[9] = 78;
        pkt[10] = 1;

        let notif = parse_incoming_packet(&pkt).expect("Should parse AA FA D0 notification");
        assert_eq!(notif.response_opcode, 0xD0);
        assert_eq!(notif.battery_percentage, Some(78));
        assert_eq!(notif.is_charging, Some(true));

        // Keepalive '8''8' should be ignored
        pkt[2] = 0x38;
        pkt[3] = 0x38;
        assert!(parse_incoming_packet(&pkt).is_none());
    }

    #[test]
    fn test_dpi_and_sensor_packet_layout() {
        let mut prof = MouseProfile::default();
        prof.active_dpi_stage = 3;
        prof.report_rate_hz = 2000;
        prof.debounce_time_ms = 6;
        prof.sleep_time_min = 10;
        prof.sensor = SensorConfig {
            lod_high: true,
            ripple_control: true,
            angle_snap: true,
            motion_sync: true,
        };
        prof.dpi_stages = vec![
            DpiStage { index: 1, dpi: 400, color: "#FF0000".to_string(), enabled: true },
            DpiStage { index: 2, dpi: 1200, color: "#00FF00".to_string(), enabled: true },
            DpiStage { index: 3, dpi: 2400, color: "#0000FF".to_string(), enabled: true },
            DpiStage { index: 4, dpi: 4800, color: "#FFFF00".to_string(), enabled: true },
            DpiStage { index: 5, dpi: 9600, color: "#00FFFF".to_string(), enabled: true },
            DpiStage { index: 6, dpi: 18000, color: "#FF00FF".to_string(), enabled: true },
        ];

        let pkt = build_full_dpi_and_sensor_packet(&prof);
        assert_eq!(pkt[0], 0x00);
        assert_eq!(pkt[1], 0x55);
        assert_eq!(pkt[2], 0x0F);
        assert_eq!(pkt[3], 0xAE);
        assert_eq!(pkt[5], 0x2E); // Full 46-byte block length (not 0x0A!)
        assert_eq!(pkt[8], 0x00);
        assert_eq!(pkt[9], 0x00);
        assert_eq!(pkt[11], 0x05); // 2000 Hz
        assert_eq!(pkt[12], 0x06); // 6 stages
        assert_eq!(pkt[13], 0x03); // 1-based active stage 3

        let expected: [u16; 6] = [400, 1200, 2400, 4800, 9600, 18000];
        for (i, &exp) in expected.iter().enumerate() {
            let got = u16::from_le_bytes([pkt[14 + i * 2], pkt[15 + i * 2]]);
            assert_eq!(got, exp, "DPI stage {} mismatch", i + 1);
        }

        assert_eq!(pkt[49], 2); // LOD high
        assert_eq!(pkt[51], 0x10 | 0x01 | 0x20); // MotionSync | AngleSnap | Ripple
        assert_eq!(pkt[52], 6); // Debounce
        assert_eq!(pkt[53], 10); // Sleep
        assert_eq!(pkt[4], calculate_checksum(&pkt));
    }

    #[test]
    fn test_active_dpi_packet_layout() {
        let pkt = build_active_dpi_packet(4);
        assert_eq!(pkt[2], 0x21);
        assert_eq!(pkt[3], 0xA5);
        assert_eq!(pkt[5], 0x03);
        assert_eq!(pkt[8], 0x00);
        assert_eq!(pkt[11], 0x04);
    }

    #[test]
    fn test_button_mapping_packet_offsets_and_action_codes() {
        let mut prof = MouseProfile::default();
        // Verify defaults: Botão 4 = Forward -> slot 4 (p[25..29]), Botão 5 = Backward -> slot 3 (p[21..25])
        // Botão 8 = Scroll Down -> slot 6 (p[33..37]), Botão 7 = Scroll Up -> slot 7 (p[37..41])
        let def_pkt = build_button_mapping_packet(&prof.buttons);
        assert_eq!(&def_pkt[21..25], &[0x20, 0x08, 0x00, 0x00]); // Slot 3: Botão 5 (Backward)
        assert_eq!(&def_pkt[25..29], &[0x20, 0x10, 0x00, 0x00]); // Slot 4: Botão 4 (Forward)
        assert_eq!(&def_pkt[33..37], &[0x21, 0x38, 0xFF, 0x00]); // Slot 6: Botão 8 (Scroll Down)
        assert_eq!(&def_pkt[37..41], &[0x21, 0x38, 0x01, 0x00]); // Slot 7: Botão 7 (Scroll Up)

        // Set Button 3 -> Double Click (0x20 0x01 0x02 0x00)
        prof.buttons[2].action_code = 0x0120;
        prof.buttons[2].extra_code = 0x0200;
        // Set Button 6 -> DPI+ (0xF0 0x01 0x01 0x00)
        prof.buttons[5].action_code = 0x01F0;
        prof.buttons[5].extra_code = 0x0100;
        // Set Button 7 -> Scroll Up (0x21 0x38 0x01 0x00) -> Slot 7 (p[37..41])
        prof.buttons[6].action_code = 0x3821;
        prof.buttons[6].extra_code = 0x0100;
        // Set Button 8 -> Volume Up via legacy 0x0124 -> Slot 6 (p[33..37])
        prof.buttons[7].action_code = 0x0124;
        prof.buttons[7].extra_code = 0x0000;

        let pkt = build_button_mapping_packet(&prof.buttons);
        assert_eq!(pkt[1], 0x55);
        assert_eq!(pkt[2], 0x09);
        assert_eq!(pkt[3], 0xA5);
        assert_eq!(pkt[5], 0x20);
        assert_eq!(pkt[8], 0x00); // Profile slot 0
        assert_eq!(&pkt[9..13], &[0x20, 0x01, 0x00, 0x00]);
        assert_eq!(&pkt[17..21], &[0x20, 0x01, 0x02, 0x00]);
        assert_eq!(&pkt[29..33], &[0xF0, 0x01, 0x01, 0x00]);
        assert_eq!(&pkt[33..37], &[0x30, 0xE9, 0x00, 0x00]);
        assert_eq!(&pkt[37..41], &[0x21, 0x38, 0x01, 0x00]);
        assert_eq!(pkt[4], calculate_checksum(&pkt));
    }

    #[test]
    fn test_open_and_apply_dpi() {
        if let Ok(api) = hidapi::HidApi::new() {
            for dev_info in api.device_list() {
                if (dev_info.vendor_id() == RS7_VID_USB || dev_info.vendor_id() == RS7_VID_24G)
                    && dev_info.product_id() == RS7_PID
                    && (dev_info.interface_number() == RS7_INTERFACE_MI
                        || dev_info.usage_page() == 0xFF01
                        || dev_info.path().to_string_lossy().to_uppercase().contains("MI_02"))
                {
                    if let Ok(dev) = dev_info.open_device(&api) {
                        println!("Writing DPI packet to physical mouse...");
                        let stages = vec![
                            DpiStage { index: 1, dpi: 400, color: "#FF0000".to_string(), enabled: true },
                            DpiStage { index: 2, dpi: 1200, color: "#0000FF".to_string(), enabled: true },
                            DpiStage { index: 3, dpi: 4800, color: "#00FF00".to_string(), enabled: true },
                            DpiStage { index: 4, dpi: 9600, color: "#FFFF00".to_string(), enabled: true },
                            DpiStage { index: 5, dpi: 18000, color: "#00FFFF".to_string(), enabled: true },
                            DpiStage { index: 6, dpi: 24000, color: "#FF00FF".to_string(), enabled: true },
                        ];
                        let pkt = build_dpi_packet(&stages, 2);
                        let res = dev.write(&pkt);
                        println!("Write DPI packet result: {:?}", res);
                        let mut buf = [0u8; 65];
                        let r = dev.read_timeout(&mut buf, 200);
                        println!("Read response to DPI write: {:?}", r);
                        if let Ok(n) = r {
                            println!("Response bytes ({}): {:02X?}", n, &buf[..n]);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn test_classify_hid_candidate_usb_wireless_and_bluetooth() {
        assert_eq!(
            classify_hid_candidate(
                RS7_VID_USB,
                RS7_PID,
                2,
                0xFF01,
                r"\\?\hid#vid_a8a4&pid_2255&mi_02#7&1234"
            ),
            Some(HidCandidateKind::UsbControl)
        );
        assert_eq!(
            classify_hid_candidate(
                RS7_VID_24G,
                RS7_PID,
                2,
                0xFF01,
                r"\\?\hid#vid_a8a5&pid_2255&mi_02#7&1234"
            ),
            Some(HidCandidateKind::WirelessControl)
        );
        // Standard mouse/consumer endpoints on USB/2.4G must be rejected
        assert_eq!(
            classify_hid_candidate(
                RS7_VID_24G,
                RS7_PID,
                0,
                0x0001,
                r"\\?\hid#vid_a8a5&pid_2255&mi_00&col01#7&1234"
            ),
            None
        );
        // Bluetooth LE HID-over-GATT RS7 mouse (2717:32B0)
        assert_eq!(
            classify_hid_candidate(
                RS7_VID_BT,
                RS7_PID_BT,
                -1,
                0x0001,
                r"\\?\hid#{00001812-0000-1000-8000-00805f9b34fb}_dev_vid&012717_pid&32b0&col01"
            ),
            Some(HidCandidateKind::BluetoothHidOnly)
        );
        assert_eq!(
            classify_hid_candidate(
                RS7_VID_BT,
                RS7_PID_BT,
                -1,
                0x000C,
                r"\\?\hid#{00001812-0000-1000-8000-00805f9b34fb}_dev_vid&012717_pid&32b0&col02"
            ),
            Some(HidCandidateKind::BluetoothHidOnly)
        );
        // Unrelated Bluetooth/USB devices must not match
        assert_eq!(
            classify_hid_candidate(0x1C4F, 0x0002, 0, 0x0001, r"\\?\hid#vid_1c4f&pid_0002"),
            None
        );
    }
}
