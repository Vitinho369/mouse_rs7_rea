use crate::protocol::{MacroDefinition, MacroItem, MouseProfile};
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, Event};
use quick_xml::reader::Reader;
use quick_xml::writer::Writer;
use std::io::Cursor;

/// Export mouse profile to RS7-compatible XML string
pub fn export_profile_to_xml(profile: &MouseProfile) -> Result<String, String> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    
    // <?xml version="1.0" encoding="UTF-8"?>
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(|e| e.to_string())?;

    // <profile>
    writer
        .write_event(Event::Start(BytesStart::new("profile")))
        .map_err(|e| e.to_string())?;

    // <profileinfo ...>
    let mut pinfo = BytesStart::new("profileinfo");
    pinfo.push_attribute(("name", profile.name.as_str()));
    let deb_str = profile.debounce_time_ms.to_string();
    pinfo.push_attribute(("debounce_time", deb_str.as_str()));
    let rep_str = profile.report_rate_hz.to_string();
    pinfo.push_attribute(("report_rate", rep_str.as_str()));
    pinfo.push_attribute(("lod", if profile.sensor.lod_high { "2.0" } else { "1.0" }));
    pinfo.push_attribute(("ripple", if profile.sensor.ripple_control { "1" } else { "0" }));
    pinfo.push_attribute(("angle_snap", if profile.sensor.angle_snap { "1" } else { "0" }));
    pinfo.push_attribute(("motion_sync", if profile.sensor.motion_sync { "1" } else { "0" }));
    let sleep_str = profile.sleep_time_min.to_string();
    pinfo.push_attribute(("sleep_time", sleep_str.as_str()));
    writer.write_event(Event::Start(pinfo)).map_err(|e| e.to_string())?;

    // <keyitems>
    writer.write_event(Event::Start(BytesStart::new("keyitems"))).map_err(|e| e.to_string())?;
    for btn in &profile.buttons {
        let mut item = BytesStart::new("item");
        let id_str = btn.id.to_string();
        item.push_attribute(("key_code", id_str.as_str()));
        let type_str = btn.action_type.to_string();
        item.push_attribute(("macro_type", type_str.as_str()));
        let val_str = btn.action_code.to_string();
        item.push_attribute(("macro_value", val_str.as_str()));
        let extra_str = btn.extra_code.to_string();
        item.push_attribute(("macro_value2", extra_str.as_str()));
        item.push_attribute(("macro_value3", "0"));
        item.push_attribute(("macro_desc", btn.description.as_str()));
        writer.write_event(Event::Empty(item)).map_err(|e| e.to_string())?;
    }
    writer.write_event(Event::End(BytesEnd::new("keyitems"))).map_err(|e| e.to_string())?;

    // <Mouse_DPI active_stage="...">
    let mut dpi_elem = BytesStart::new("Mouse_DPI");
    let act_str = profile.active_dpi_stage.to_string();
    dpi_elem.push_attribute(("active_stage", act_str.as_str()));
    writer.write_event(Event::Start(dpi_elem)).map_err(|e| e.to_string())?;

    for (i, stage) in profile.dpi_stages.iter().enumerate() {
        let tag_name = format!("DPI{}", i + 1);
        let mut d_item = BytesStart::new(tag_name.as_str());
        let val_str = stage.dpi.to_string();
        d_item.push_attribute(("value", val_str.as_str()));
        d_item.push_attribute(("color", stage.color.as_str()));
        d_item.push_attribute(("enabled", if stage.enabled { "1" } else { "0" }));
        writer.write_event(Event::Empty(d_item)).map_err(|e| e.to_string())?;
    }
    writer.write_event(Event::End(BytesEnd::new("Mouse_DPI"))).map_err(|e| e.to_string())?;

    // </profileinfo>
    writer.write_event(Event::End(BytesEnd::new("profileinfo"))).map_err(|e| e.to_string())?;

    // </profile>
    writer.write_event(Event::End(BytesEnd::new("profile"))).map_err(|e| e.to_string())?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// Import mouse profile from XML string
pub fn import_profile_from_xml(xml: &str) -> Result<MouseProfile, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut profile = MouseProfile::default();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                match e.name().as_ref() {
                    b"profileinfo" => {
                        for attr in e.attributes().flatten() {
                            let key = String::from_utf8_lossy(attr.key.as_ref());
                            let val = String::from_utf8_lossy(&attr.value);
                            match key.as_ref() {
                                "name" => profile.name = val.to_string(),
                                "debounce_time" => profile.debounce_time_ms = val.parse().unwrap_or(4),
                                "report_rate" => profile.report_rate_hz = val.parse().unwrap_or(1000),
                                "lod" => profile.sensor.lod_high = val.contains("2.0"),
                                "ripple" => profile.sensor.ripple_control = val == "1",
                                "angle_snap" => profile.sensor.angle_snap = val == "1",
                                "motion_sync" => profile.sensor.motion_sync = val == "1",
                                "sleep_time" => profile.sleep_time_min = val.parse().unwrap_or(5),
                                _ => {}
                            }
                        }
                    }
                    b"item" => {
                        let mut btn_id: Option<u8> = None;
                        let mut action_type: u8 = 1;
                        let mut action_code: u16 = 0;
                        let mut extra_code: u16 = 0;
                        let mut desc = String::new();

                        for attr in e.attributes().flatten() {
                            let key = String::from_utf8_lossy(attr.key.as_ref());
                            let val = String::from_utf8_lossy(&attr.value);
                            match key.as_ref() {
                                "key_code" => btn_id = val.parse().ok(),
                                "macro_type" => action_type = val.parse().unwrap_or(1),
                                "macro_value" => action_code = val.parse().unwrap_or(0),
                                "macro_value2" => extra_code = val.parse().unwrap_or(0),
                                "macro_desc" => desc = val.to_string(),
                                _ => {}
                            }
                        }

                        if let Some(id) = btn_id {
                            if let Some(btn) = profile.buttons.iter_mut().find(|b| b.id == id) {
                                btn.action_type = action_type;
                                btn.action_code = action_code;
                                btn.extra_code = extra_code;
                                if !desc.is_empty() {
                                    btn.description = desc;
                                }
                            }
                        }
                    }
                    b"Mouse_DPI" => {
                        for attr in e.attributes().flatten() {
                            let key = String::from_utf8_lossy(attr.key.as_ref());
                            let val = String::from_utf8_lossy(&attr.value);
                            if key == "active_stage" {
                                profile.active_dpi_stage = val.parse().unwrap_or(1);
                            }
                        }
                    }
                    name if name.starts_with(b"DPI") => {
                        let stage_idx_str = String::from_utf8_lossy(&name[3..]);
                        if let Ok(idx) = stage_idx_str.parse::<usize>() {
                            if idx >= 1 && idx <= 6 {
                                let mut dpi = 400;
                                let mut color = "#FF0000".to_string();
                                let mut enabled = true;

                                for attr in e.attributes().flatten() {
                                    let key = String::from_utf8_lossy(attr.key.as_ref());
                                    let val = String::from_utf8_lossy(&attr.value);
                                    match key.as_ref() {
                                        "value" => dpi = val.parse().unwrap_or(400),
                                        "color" => color = val.to_string(),
                                        "enabled" => enabled = val != "0",
                                        _ => {}
                                    }
                                }

                                if let Some(stg) = profile.dpi_stages.get_mut(idx - 1) {
                                    stg.dpi = dpi;
                                    stg.color = color;
                                    stg.enabled = enabled;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("Erro ao ler XML: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    Ok(profile)
}

/// Export macro to XML string
pub fn export_macro_to_xml(m: &MacroDefinition) -> Result<String, String> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(|e| e.to_string())?;

    writer
        .write_event(Event::Start(BytesStart::new("macroinfo")))
        .map_err(|e| e.to_string())?;

    let mut melem = BytesStart::new("macro");
    melem.push_attribute(("macro_name", m.name.as_str()));
    let times_str = m.play_times.to_string();
    melem.push_attribute(("play_times", times_str.as_str()));
    let dtyp_str = m.delay_type.to_string();
    melem.push_attribute(("delay_type", dtyp_str.as_str()));
    let dtime_str = m.delay_time.to_string();
    melem.push_attribute(("delay_time", dtime_str.as_str()));
    let loop_str = m.loop_mode.to_string();
    melem.push_attribute(("loop_mode", loop_str.as_str()));
    writer.write_event(Event::Start(melem)).map_err(|e| e.to_string())?;

    writer.write_event(Event::Start(BytesStart::new("macroitems"))).map_err(|e| e.to_string())?;
    for item in &m.items {
        let mut ielem = BytesStart::new("item");
        let idx_str = item.index.to_string();
        ielem.push_attribute(("index", idx_str.as_str()));
        let typ_str = item.item_type.to_string();
        ielem.push_attribute(("type", typ_str.as_str()));
        let val_str = item.value.to_string();
        ielem.push_attribute(("value", val_str.as_str()));
        let time_str = item.timestamp.to_string();
        ielem.push_attribute(("timestamp", time_str.as_str()));
        ielem.push_attribute(("desc", item.desc.as_str()));
        writer.write_event(Event::Empty(ielem)).map_err(|e| e.to_string())?;
    }
    writer.write_event(Event::End(BytesEnd::new("macroitems"))).map_err(|e| e.to_string())?;

    writer.write_event(Event::End(BytesEnd::new("macro"))).map_err(|e| e.to_string())?;
    writer.write_event(Event::End(BytesEnd::new("macroinfo"))).map_err(|e| e.to_string())?;

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// Import macro from XML string
pub fn import_macro_from_xml(xml: &str) -> Result<MacroDefinition, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut m = MacroDefinition {
        id: uuid_simple(),
        name: "Nova Macro".to_string(),
        play_times: 1,
        delay_type: 0,
        delay_time: 10,
        loop_mode: 0,
        items: Vec::new(),
    };

    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                match e.name().as_ref() {
                    b"macro" => {
                        for attr in e.attributes().flatten() {
                            let key = String::from_utf8_lossy(attr.key.as_ref());
                            let val = String::from_utf8_lossy(&attr.value);
                            match key.as_ref() {
                                "macro_name" => m.name = val.to_string(),
                                "play_times" => m.play_times = val.parse().unwrap_or(1),
                                "delay_type" => m.delay_type = val.parse().unwrap_or(0),
                                "delay_time" => m.delay_time = val.parse().unwrap_or(10),
                                "loop_mode" => m.loop_mode = val.parse().unwrap_or(0),
                                _ => {}
                            }
                        }
                    }
                    b"item" => {
                        let mut index = 0;
                        let mut item_type = 1;
                        let mut value = 0;
                        let mut timestamp = 50;
                        let mut desc = String::new();

                        for attr in e.attributes().flatten() {
                            let key = String::from_utf8_lossy(attr.key.as_ref());
                            let val = String::from_utf8_lossy(&attr.value);
                            match key.as_ref() {
                                "index" => index = val.parse().unwrap_or(0),
                                "type" => item_type = val.parse().unwrap_or(1),
                                "value" => value = val.parse().unwrap_or(0),
                                "timestamp" => timestamp = val.parse().unwrap_or(50),
                                "desc" => desc = val.to_string(),
                                _ => {}
                            }
                        }

                        m.items.push(MacroItem {
                            index,
                            item_type,
                            value,
                            timestamp,
                            desc,
                        });
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("Erro ao ler XML de macro: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    Ok(m)
}

fn uuid_simple() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    format!("macro_{:x}", now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_xml_roundtrip() {
        let profile = MouseProfile::default();
        let xml = export_profile_to_xml(&profile).expect("Failed to export profile");
        assert!(xml.contains("<profile>"));
        assert!(xml.contains("debounce_time=\"4\""));

        let imported = import_profile_from_xml(&xml).expect("Failed to import profile");
        assert_eq!(imported.name, profile.name);
        assert_eq!(imported.debounce_time_ms, 4);
        assert_eq!(imported.report_rate_hz, 1000);
        assert_eq!(imported.buttons.len(), profile.buttons.len());
        assert_eq!(imported.dpi_stages[0].dpi, 400);
        assert_eq!(imported.dpi_stages[1].dpi, 1200);
    }

    #[test]
    fn test_macro_xml_roundtrip() {
        let m = MacroDefinition {
            id: "m1".to_string(),
            name: "TestMacro".to_string(),
            play_times: 2,
            delay_type: 1,
            delay_time: 20,
            loop_mode: 0,
            items: vec![
                MacroItem {
                    index: 0,
                    item_type: 1,
                    value: 65,
                    timestamp: 10,
                    desc: "KeyDown: A".to_string(),
                },
            ],
        };

        let xml = export_macro_to_xml(&m).expect("Failed to export macro");
        assert!(xml.contains("macro_name=\"TestMacro\""));

        let imported = import_macro_from_xml(&xml).expect("Failed to import macro");
        assert_eq!(imported.name, "TestMacro");
        assert_eq!(imported.play_times, 2);
        assert_eq!(imported.items.len(), 1);
        assert_eq!(imported.items[0].value, 65);
    }
}

