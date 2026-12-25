use aether_protocol::DdcDisplayInfo;

pub const DDC_BRIGHTNESS_MIN: u8 = 0;
pub const DDC_BRIGHTNESS_MAX: u8 = 100;

pub fn validate_ddc_brightness(percent: u8) -> Result<u8, &'static str> {
    if percent > DDC_BRIGHTNESS_MAX {
        return Err("ddc_brightness_out_of_range");
    }
    Ok(percent)
}

#[must_use]
pub fn parse_ddcutil_detect_brief(stdout: &str) -> Vec<DdcDisplayInfo> {
    let mut displays = Vec::new();
    let mut current_index: Option<u16> = None;
    let mut i2c_bus: Option<String> = None;
    let mut connector: Option<String> = None;
    let mut model: Option<String> = None;

    let flush = |displays: &mut Vec<DdcDisplayInfo>,
                 idx: &mut Option<u16>,
                 bus: &mut Option<String>,
                 conn: &mut Option<String>,
                 mdl: &mut Option<String>| {
        if let Some(display_index) = idx.take() {
            let clean_model = mdl
                .take()
                .map(|m| m.trim_matches(':').trim().to_owned())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| format!("Display {display_index}"));
            displays.push(DdcDisplayInfo {
                display_index,
                i2c_bus: bus.take(),
                connector: conn.take(),
                model: clean_model,
                brightness: None,
            });
        } else {
            *bus = None;
            *conn = None;
            *mdl = None;
        }
    };

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("Display ") {
            flush(
                &mut displays,
                &mut current_index,
                &mut i2c_bus,
                &mut connector,
                &mut model,
            );
            current_index = rest
                .split_whitespace()
                .next()
                .and_then(|tok| tok.parse::<u16>().ok())
                .filter(|&n| n > 0);
            continue;
        }
        if line.starts_with("Invalid display") || line.starts_with("Phantom display") {
            flush(
                &mut displays,
                &mut current_index,
                &mut i2c_bus,
                &mut connector,
                &mut model,
            );
            continue;
        }
        if current_index.is_none() {
            continue;
        }
        if let Some(val) = line.strip_prefix("I2C bus:") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                i2c_bus = Some(trimmed.to_owned());
            }
        } else if let Some(val) = line.strip_prefix("DRM connector:") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                connector = Some(trimmed.to_owned());
            }
        } else if let Some(val) = line.strip_prefix("Monitor:") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                model = Some(trimmed.to_owned());
            }
        }
    }
    flush(
        &mut displays,
        &mut current_index,
        &mut i2c_bus,
        &mut connector,
        &mut model,
    );
    displays
}

#[must_use]
pub fn parse_ddcutil_getvcp_terse(stdout: &str) -> Option<u8> {
    for raw_line in stdout.lines() {
        let parts: Vec<&str> = raw_line.split_whitespace().collect();
        if parts.len() >= 5 && parts[0] == "VCP" && parts[1] == "10" && parts[2] == "C" {
            let current = parts[3].parse::<u32>().ok()?;
            let max = parts[4].parse::<u32>().ok()?;
            if max == 0 {
                return None;
            }
            let pct = (current.saturating_mul(100) + (max / 2)) / max;
            return Some(pct.min(100) as u8);
        }
    }
    None
}

#[must_use]
pub fn parse_ddcutil_getvcp_human(stdout: &str) -> Option<u8> {
    for raw_line in stdout.lines() {
        let Some(cur_idx) = raw_line.find("current value =") else {
            continue;
        };
        let Some(after_cur) = raw_line.get(cur_idx + "current value =".len()..) else {
            continue;
        };
        let Some(current) = after_cur
            .split(',')
            .next()
            .and_then(|s| s.trim().parse::<u32>().ok())
        else {
            continue;
        };
        let Some(max_idx) = raw_line.find("max value =") else {
            continue;
        };
        let Some(after_max) = raw_line.get(max_idx + "max value =".len()..) else {
            continue;
        };
        let Some(max) = after_max
            .split([',', ' '])
            .find(|s| !s.is_empty())
            .and_then(|s| s.trim().parse::<u32>().ok())
        else {
            continue;
        };
        if max == 0 {
            continue;
        }
        let pct = (current.saturating_mul(100) + (max / 2)) / max;
        return Some(pct.min(100) as u8);
    }
    None
}

#[must_use]
pub fn parse_ddcutil_brightness(stdout: &str) -> Option<u8> {
    parse_ddcutil_getvcp_terse(stdout).or_else(|| parse_ddcutil_getvcp_human(stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ddc_brightness_range() {
        assert_eq!(validate_ddc_brightness(0), Ok(0));
        assert_eq!(validate_ddc_brightness(55), Ok(55));
        assert_eq!(validate_ddc_brightness(100), Ok(100));
        assert_eq!(
            validate_ddc_brightness(101),
            Err("ddc_brightness_out_of_range")
        );
        assert_eq!(
            validate_ddc_brightness(u8::MAX),
            Err("ddc_brightness_out_of_range")
        );
    }

    #[test]
    fn ignores_invalid_display_blocks_and_parses_valid_monitors() {
        let sample = "\
Invalid display
   I2C bus:          /dev/i2c-5
   DRM connector:    card1-eDP-1
   drm_connector_id: 783
   Monitor:          BOE::

Display 1
   I2C bus:          /dev/i2c-6
   DRM connector:    card1-DP-1
   Monitor:          DEL:DELL U2723QE:ABCD123

Display 2
   I2C bus:          /dev/i2c-7
   DRM connector:    card1-HDMI-A-1
   Monitor:          LG::
";
        let parsed = parse_ddcutil_detect_brief(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].display_index, 1);
        assert_eq!(parsed[0].i2c_bus.as_deref(), Some("/dev/i2c-6"));
        assert_eq!(parsed[0].connector.as_deref(), Some("card1-DP-1"));
        assert_eq!(parsed[0].model, "DEL:DELL U2723QE:ABCD123");
        assert_eq!(parsed[1].display_index, 2);
        assert_eq!(parsed[1].model, "LG");
    }

    #[test]
    fn parses_terse_and_human_vcp10_brightness() {
        assert_eq!(parse_ddcutil_brightness("VCP 10 C 50 100\n"), Some(50));
        assert_eq!(parse_ddcutil_brightness("VCP 10 C 128 255\n"), Some(50));
        assert_eq!(parse_ddcutil_brightness("VCP 10 C 300 200\n"), Some(100));
        assert_eq!(parse_ddcutil_brightness("VCP 10 C 50 0\n"), None);
        assert_eq!(
            parse_ddcutil_brightness(
                "VCP code 0x10 (Brightness                    ): current value =    75, max value =   100\n"
            ),
            Some(75)
        );
        assert_eq!(parse_ddcutil_brightness("unexpected output"), None);
    }
}
