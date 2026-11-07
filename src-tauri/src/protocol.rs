use serde::{Deserialize, Serialize};

pub const RS7_VID_USB: u16 = 0xA8A4;
pub const RS7_VID_24G: u16 = 0xA8A5;
pub const RS7_PID: u16 = 0x2255;
pub const RS7_INTERFACE_MI: i32 = 2;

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
                DpiStage { index: 1, dpi: 800, color: "#FF0000".to_string(), enabled: true },
                DpiStage { index: 2, dpi: 1600, color: "#0000FF".to_string(), enabled: true },
                DpiStage { index: 3, dpi: 3200, color: "#00FF00".to_string(), enabled: true },
                DpiStage { index: 4, dpi: 6400, color: "#FFFF00".to_string(), enabled: true },
                DpiStage { index: 5, dpi: 12000, color: "#00FFFF".to_string(), enabled: true },
                DpiStage { index: 6, dpi: 26000, color: "#FF00FF".to_string(), enabled: true },
            ],
            buttons: vec![
                ButtonConfig { id: 1, name: "Botão 1".to_string(), action_type: 1, action_code: 0x0120, description: "Clique Esquerdo".to_string() },
                ButtonConfig { id: 2, name: "Botão 2".to_string(), action_type: 1, action_code: 0x0220, description: "Clique Direito".to_string() },
                ButtonConfig { id: 3, name: "Botão 3".to_string(), action_type: 1, action_code: 0x0420, description: "Clique Central".to_string() },
                ButtonConfig { id: 4, name: "Botão 4".to_string(), action_type: 1, action_code: 0x0820, description: "Avançar".to_string() },
                ButtonConfig { id: 5, name: "Botão 5".to_string(), action_type: 1, action_code: 0x1020, description: "Voltar".to_string() },
                ButtonConfig { id: 6, name: "Botão 6".to_string(), action_type: 2, action_code: 0x5521, description: "Ciclar DPI".to_string() },
                ButtonConfig { id: 7, name: "Botão 7".to_string(), action_type: 3, action_code: 0x0321, description: "Ciclar Taxa de Relatório".to_string() },
                ButtonConfig { id: 8, name: "Botão 8".to_string(), action_type: 4, action_code: 0x0000, description: "Troca de Perfil".to_string() },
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

pub fn build_report_rate_packet(rate_hz: u32) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x08;
    p[3] = 0xA5;
    p[5] = 0x20;
    p[6] = 0x00;
    p[7] = 0x00;
    let rate_code: u8 = match rate_hz {
        125 => 1,
        250 => 2,
        500 => 3,
        1000 => 4,
        2000 => 5,
        4000 => 6,
        8000 => 7,
        _ => 4,
    };
    p[8] = rate_code;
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

pub fn build_dpi_and_sensor_packet(
    stages: &[DpiStage],
    active_stage: u8,
    sensor: &SensorConfig,
) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x0F;
    p[3] = 0xAE;
    p[5] = 0x0A; // Write / Set command code
    p[6] = 0x2E; // Block length: 46 bytes (0x2E)
    p[7] = 0x00;

    let active_idx = active_stage.saturating_sub(1).clamp(0, 5);
    p[8] = active_idx;
    p[9] = 0x00;
    p[10] = 0x00;
    p[11] = 0x00;
    p[12] = 0x06; // Total stages = 6
    p[13] = active_idx;

    // Default DPI values if stages are empty
    let default_dpis: [u16; 6] = [800, 1600, 3200, 6400, 12000, 26000];
    let default_colors: [(u8, u8, u8); 6] = [
        (255, 0, 0),     // Red
        (0, 0, 255),     // Blue
        (0, 255, 0),     // Green
        (255, 255, 0),   // Yellow
        (0, 255, 255),   // Cyan
        (255, 0, 255),   // Magenta
    ];

    // Bytes 14..25: Raw 16-bit little-endian DPI values (NOT divided by 50!)
    for i in 0..6 {
        let dpi_val: u16 = if let Some(st) = stages.get(i) {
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
        let (r, g, b) = if let Some(st) = stages.get(i) {
            parse_hex_color(&st.color)
        } else {
            default_colors[i]
        };
        let offset = 26 + (i * 3);
        p[offset] = r;
        p[offset + 1] = g;
        p[offset + 2] = b;
    }

    // Bytes 44..47: Sensor parameters
    p[44] = if sensor.lod_high { 2 } else { 1 };
    p[45] = if sensor.ripple_control { 1 } else { 0 };
    p[46] = if sensor.angle_snap { 1 } else { 0 };
    p[47] = if sensor.motion_sync { 1 } else { 0 };

    finalize_packet(&mut p);
    p
}

pub fn build_active_dpi_packet(active_stage: u8) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x21;
    p[3] = 0xA5;
    p[5] = 0x03;
    p[6] = 0x00;
    p[7] = 0x00;
    p[8] = active_stage.saturating_sub(1).clamp(0, 5);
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

pub fn build_button_mapping_packet(buttons: &[ButtonConfig]) -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x09;
    p[3] = 0xA5;
    p[5] = 0x20;
    p[6] = 0x01;
    p[7] = 0x01;
    
    // Default standard mappings if buttons is empty or partial
    let default_codes: [u16; 8] = [
        0x2001, // Button 1: Left Click (0x20 0x01)
        0x2002, // Button 2: Right Click (0x20 0x02)
        0x2004, // Button 3: Middle Click (0x20 0x04)
        0x2008, // Button 4: Forward (0x20 0x08)
        0x2010, // Button 5: Back (0x20 0x10)
        0x2155, // Button 6: DPI Loop (0x21 0x55)
        0x2138, // Button 7: Polling rate / special (0x21 0x38)
        0x2138, // Button 8: Profile (0x21 0x38)
    ];

    for i in 0..8 {
        let offset = 8 + (i * 4);
        if offset + 3 < PACKET_SIZE {
            let code = if let Some(btn) = buttons.get(i) {
                // If the code was stored as 0x0120 (little-endian), normalize to big-endian 0x2001
                if btn.action_code == 0x0120 { 0x2001 }
                else if btn.action_code == 0x0220 { 0x2002 }
                else if btn.action_code == 0x0420 { 0x2004 }
                else if btn.action_code == 0x0820 { 0x2008 }
                else if btn.action_code == 0x1020 { 0x2010 }
                else if btn.action_code == 0x5521 { 0x2155 }
                else if (btn.action_code & 0xFF) == 0x20 || (btn.action_code & 0xFF) == 0x21 || (btn.action_code & 0xFF) == 0x24 {
                    // Swap bytes if high byte is 0x20/0x21
                    ((btn.action_code & 0xFF) << 8) | ((btn.action_code >> 8) & 0xFF)
                } else {
                    btn.action_code
                }
            } else {
                default_codes[i]
            };

            p[offset] = ((code >> 8) & 0xFF) as u8;
            p[offset + 1] = (code & 0xFF) as u8;
            p[offset + 2] = 0x00;
            p[offset + 3] = 0x00;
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

/// Query command to read status, battery and firmware
pub fn build_query_device_packet() -> [u8; PACKET_SIZE] {
    let mut p = [0u8; PACKET_SIZE];
    p[1] = 0x55;
    p[2] = 0x03; // Real device status query opcode
    p[3] = 0x00;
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
    pub notification_type: String,
    pub battery_percentage: Option<u8>,
    pub is_charging: Option<bool>,
    pub dpi_index: Option<u8>,
    pub report_rate_hz: Option<u32>,
    pub connection_mode: Option<ConnectionType>,
    pub firmware_str: Option<String>,
}

pub fn parse_incoming_packet(data: &[u8]) -> Option<DeviceNotification> {
    if data.len() < 4 {
        return None;
    }
    
    let slice = if data[0] == 0x00 && data.len() > 4 { &data[1..] } else { data };
    
    if slice[0] != 0xAA && slice[0] != 0xFA {
        return None;
    }

    let cmd_type = slice[1]; // Notice: in responses like [AA, 03, ...] byte 1 is opcode!
    match cmd_type {
        0x03 => {
            // Status and battery query response!
            // [AA, 03, 00, battery_pct, status, ...]
            let pct = slice[3].min(100);
            let status_code = slice[4];
            let charging = status_code == 0x38 || status_code == 1;
            let fw = if slice.len() > 8 {
                let fw_slice = &slice[8..];
                String::from_utf8_lossy(fw_slice).trim_matches('\0').to_string()
            } else {
                "".to_string()
            };

            Some(DeviceNotification {
                notification_type: "device_status".to_string(),
                battery_percentage: Some(pct),
                is_charging: Some(charging),
                dpi_index: None,
                report_rate_hz: None,
                connection_mode: Some(ConnectionType::Wireless24G),
                firmware_str: Some(fw),
            })
        }
        0xD0 => {
            let pct = slice[3].min(100);
            let charging = slice[4] == 1;
            Some(DeviceNotification {
                notification_type: "battery".to_string(),
                battery_percentage: Some(pct),
                is_charging: Some(charging),
                dpi_index: None,
                report_rate_hz: None,
                connection_mode: None,
                firmware_str: None,
            })
        }
        0x10 => {
            let idx = slice[3];
            Some(DeviceNotification {
                notification_type: "dpi".to_string(),
                battery_percentage: None,
                is_charging: None,
                dpi_index: Some(idx),
                report_rate_hz: None,
                connection_mode: None,
                firmware_str: None,
            })
        }
        0x11 => {
            let hz = match slice[3] {
                1 => 125,
                2 => 250,
                3 => 500,
                4 => 1000,
                5 => 2000,
                6 => 4000,
                7 => 8000,
                _ => 1000,
            };
            Some(DeviceNotification {
                notification_type: "report_rate".to_string(),
                battery_percentage: None,
                is_charging: None,
                dpi_index: None,
                report_rate_hz: Some(hz),
                connection_mode: None,
                firmware_str: None,
            })
        }
        0x50 | 0x60 => {
            let mode = if slice[3] == 1 {
                ConnectionType::Usb
            } else if slice[3] == 2 {
                ConnectionType::Wireless24G
            } else {
                ConnectionType::Bluetooth
            };
            Some(DeviceNotification {
                notification_type: "connection".to_string(),
                battery_percentage: None,
                is_charging: None,
                dpi_index: None,
                report_rate_hz: None,
                connection_mode: Some(mode),
                firmware_str: None,
            })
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
                            DpiStage { index: 1, dpi: 800, color: "#FF0000".to_string(), enabled: true },
                            DpiStage { index: 2, dpi: 1600, color: "#0000FF".to_string(), enabled: true },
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
}
