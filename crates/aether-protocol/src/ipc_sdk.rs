use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;
use crate::ipc::MAX_IPC_FRAME_BYTES;
use crate::types::{HexColor, WidgetId};

pub const AETHER_IPC_SDK_VERSION: u32 = 1;
pub const MAX_WIDGET_ELEMENTS: usize = 8;
pub const MAX_WIDGET_SPARKLINE_POINTS: usize = 64;
pub const MAX_WIDGET_TEXT_LEN: usize = 128;
pub const MAX_ACTION_ID_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum WidgetElement {
    Metric {
        label: String,
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accent: Option<HexColor>,
    },
    Sparkline {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        samples: Vec<u16>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accent: Option<HexColor>,
    },
    ActionButton {
        label: String,
        action_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accent: Option<HexColor>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeclarativeWidgetPayload {
    pub sdk_version: u32,
    pub id: WidgetId,
    pub title: String,
    pub elements: Vec<WidgetElement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
}

fn is_valid_action_id(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= MAX_ACTION_ID_LEN
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b':')
}

fn check_text_field(value: &str, max_len: usize, field: &'static str) -> Result<(), ProtocolError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > max_len {
        return Err(ProtocolError::InvalidWidgetPayload(format!(
            "widget field '{field}' must be 1..={max_len} bytes"
        )));
    }
    Ok(())
}

impl DeclarativeWidgetPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.sdk_version != AETHER_IPC_SDK_VERSION {
            return Err(ProtocolError::InvalidWidgetPayload(format!(
                "unsupported sdk_version: {}",
                self.sdk_version
            )));
        }
        check_text_field(&self.title, MAX_WIDGET_TEXT_LEN, "title")?;
        if let Some(tip) = &self.tooltip {
            check_text_field(tip, MAX_WIDGET_TEXT_LEN, "tooltip")?;
        }
        if self.elements.is_empty() || self.elements.len() > MAX_WIDGET_ELEMENTS {
            return Err(ProtocolError::InvalidWidgetPayload(format!(
                "elements count must be 1..={MAX_WIDGET_ELEMENTS}"
            )));
        }
        for el in &self.elements {
            match el {
                WidgetElement::Metric {
                    label, value, unit, ..
                } => {
                    check_text_field(label, MAX_WIDGET_TEXT_LEN, "metric.label")?;
                    check_text_field(value, MAX_WIDGET_TEXT_LEN, "metric.value")?;
                    if let Some(u) = unit {
                        check_text_field(u, 24, "metric.unit")?;
                    }
                }
                WidgetElement::Sparkline { label, samples, .. } => {
                    if let Some(lbl) = label {
                        check_text_field(lbl, MAX_WIDGET_TEXT_LEN, "sparkline.label")?;
                    }
                    if samples.is_empty() || samples.len() > MAX_WIDGET_SPARKLINE_POINTS {
                        return Err(ProtocolError::InvalidWidgetPayload(format!(
                            "sparkline.samples length must be 1..={MAX_WIDGET_SPARKLINE_POINTS}"
                        )));
                    }
                }
                WidgetElement::ActionButton {
                    label, action_id, ..
                } => {
                    check_text_field(label, MAX_WIDGET_TEXT_LEN, "action_button.label")?;
                    if !is_valid_action_id(action_id) {
                        return Err(ProtocolError::InvalidWidgetPayload(
                            "action_button.action_id must match [A-Za-z0-9_:-]{1..=64}".to_owned(),
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

pub fn encode_widget_ndjson(payload: &DeclarativeWidgetPayload) -> Result<String, ProtocolError> {
    payload.validate()?;
    let mut line = serde_json::to_string(payload)
        .map_err(|e| ProtocolError::InvalidWidgetPayload(e.to_string()))?;
    line.push('\n');
    if line.len() > MAX_IPC_FRAME_BYTES {
        return Err(ProtocolError::InvalidWidgetPayload(format!(
            "encoded widget frame exceeds {MAX_IPC_FRAME_BYTES} bytes"
        )));
    }
    Ok(line)
}

pub fn decode_widget_ndjson(line: &str) -> Result<DeclarativeWidgetPayload, ProtocolError> {
    if line.len() > MAX_IPC_FRAME_BYTES {
        return Err(ProtocolError::InvalidWidgetPayload(format!(
            "widget frame exceeds {MAX_IPC_FRAME_BYTES} bytes"
        )));
    }
    let clean = line.trim_end_matches(['\r', '\n']);
    let payload: DeclarativeWidgetPayload = serde_json::from_str(clean)
        .map_err(|e| ProtocolError::InvalidWidgetPayload(e.to_string()))?;
    payload.validate()?;
    Ok(payload)
}

#[must_use]
pub const fn so_peercred_allows(peer_uid: u32, daemon_uid: u32) -> bool {
    peer_uid == daemon_uid
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_widget() -> Result<DeclarativeWidgetPayload, ProtocolError> {
        Ok(DeclarativeWidgetPayload {
            sdk_version: AETHER_IPC_SDK_VERSION,
            id: WidgetId::new("sys-load")?,
            title: "Build Node".to_owned(),
            elements: vec![
                WidgetElement::Metric {
                    label: "CPU".to_owned(),
                    value: "42".to_owned(),
                    unit: Some("%".to_owned()),
                    accent: Some(HexColor::new("#ff9e64")?),
                },
                WidgetElement::Sparkline {
                    label: Some("Trend".to_owned()),
                    samples: vec![12, 18, 25, 42, 39, 44],
                    accent: None,
                },
                WidgetElement::ActionButton {
                    label: "Rebuild".to_owned(),
                    action_id: "build:trigger".to_owned(),
                    accent: None,
                },
            ],
            tooltip: Some("CI worker telemetry".to_owned()),
        })
    }

    #[test]
    fn roundtrips_declarative_widget_ndjson_with_all_primitives() -> Result<(), ProtocolError> {
        let widget = sample_widget()?;
        let encoded = encode_widget_ndjson(&widget)?;
        assert!(encoded.ends_with('\n'));
        assert!(encoded.len() <= MAX_IPC_FRAME_BYTES);
        let decoded = decode_widget_ndjson(&encoded)?;
        assert_eq!(decoded, widget);
        Ok(())
    }

    #[test]
    fn rejects_invalid_fields_unknown_keys_and_oversized_frames() -> Result<(), ProtocolError> {
        let mut bad = sample_widget()?;
        bad.elements.clear();
        assert!(encode_widget_ndjson(&bad).is_err());

        let mut bad_action = sample_widget()?;
        bad_action.elements = vec![WidgetElement::ActionButton {
            label: "Run".to_owned(),
            action_id: "rm -rf /".to_owned(),
            accent: None,
        }];
        assert!(encode_widget_ndjson(&bad_action).is_err());

        let mut bad_spark = sample_widget()?;
        bad_spark.elements = vec![WidgetElement::Sparkline {
            label: None,
            samples: vec![1; MAX_WIDGET_SPARKLINE_POINTS + 1],
            accent: None,
        }];
        assert!(encode_widget_ndjson(&bad_spark).is_err());

        let unknown = r#"{"sdk_version":1,"id":"x","title":"X","elements":[{"kind":"metric","label":"a","value":"1"}],"evil":true}"#;
        assert!(decode_widget_ndjson(unknown).is_err());

        let oversized = "x".repeat(MAX_IPC_FRAME_BYTES + 1);
        assert!(decode_widget_ndjson(&oversized).is_err());
        Ok(())
    }

    #[test]
    fn enforces_so_peercred_same_uid_policy() {
        assert!(so_peercred_allows(1000, 1000));
        assert!(!so_peercred_allows(1001, 1000));
        assert!(!so_peercred_allows(0, 1000));
    }
}
