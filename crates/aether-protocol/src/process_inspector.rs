use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const DEFAULT_TOP_PROCESSES_LIMIT: u8 = 3;
pub const MIN_TOP_PROCESSES_LIMIT: u8 = 1;
pub const MAX_TOP_PROCESSES_LIMIT: u8 = 5;

#[must_use]
pub const fn default_top_processes_limit() -> u8 {
    DEFAULT_TOP_PROCESSES_LIMIT
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProcessCulpritEntry {
    pub pid: u32,
    pub name: String,
    #[serde(default)]
    pub uid: u32,
    #[serde(default)]
    pub cpu_percent_tenths: u32,
    #[serde(default)]
    pub cpu_ticks: u64,
    #[serde(default)]
    pub rss_kib: u64,
    #[serde(default)]
    pub protected: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct ProcessCulprit {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub rss_mib: f32,
    pub protected: bool,
}

impl Default for ProcessCulprit {
    fn default() -> Self {
        Self {
            pid: 0,
            name: String::new(),
            cpu_percent: 0.0,
            rss_mib: 0.0,
            protected: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct TopProcessesSnapshot {
    pub top_cpu: Vec<ProcessCulprit>,
    pub top_mem: Vec<ProcessCulprit>,
    pub sample_window_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProcessSignalOutcome {
    Signaled,
    DeniedProtected,
    DeniedForeignUid,
    AlreadyExited,
    InvalidPid,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::{
        IpcCommand, IpcEvent, IpcEventPayload, IpcRequest, decode_ndjson, encode_ndjson,
    };

    #[test]
    fn top_processes_and_signal_commands_default_and_round_trip() -> Result<(), crate::ProtocolError>
    {
        let raw_get = r#"{"protocol_version":1,"command":{"type":"get_top_processes"}}"#;
        let parsed_get: IpcRequest = decode_ndjson(raw_get)?;
        assert_eq!(parsed_get.command, IpcCommand::GetTopProcesses { limit: 3 });

        let raw_sig = r#"{"protocol_version":1,"command":{"type":"signal_process","pid":4242}}"#;
        let parsed_sig: IpcRequest = decode_ndjson(raw_sig)?;
        assert_eq!(
            parsed_sig.command,
            IpcCommand::SignalProcess {
                pid: 4242,
                force_kill: false,
            }
        );

        let evt = IpcEvent::new(
            7,
            IpcEventPayload::TopProcessesSnapshot {
                top_cpu: vec![ProcessCulpritEntry {
                    pid: 4242,
                    name: "firefox".to_owned(),
                    uid: 1000,
                    cpu_percent_tenths: 125,
                    cpu_ticks: 500,
                    rss_kib: 102400,
                    protected: false,
                }],
                top_mem: Vec::new(),
                limit: 3,
            },
        );
        let encoded = encode_ndjson(&evt)?;
        let decoded: IpcEvent = decode_ndjson(&encoded)?;
        assert_eq!(decoded, evt);

        let sig_evt = IpcEvent::new(
            8,
            IpcEventPayload::ProcessSignalResult {
                pid: 4242,
                ok: false,
                error: Some("denied".to_owned()),
            },
        );
        let encoded_sig = encode_ndjson(&sig_evt)?;
        let decoded_sig: IpcEvent = decode_ndjson(&encoded_sig)?;
        assert_eq!(decoded_sig, sig_evt);
        Ok(())
    }
}
