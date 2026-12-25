#![no_main]

use aether_protocol::{IpcEvent, IpcRequest, decode_ndjson};
use libfuzzer_sys::fuzz_target;

const MAX_FUZZ_BYTES: usize = 128 * 1024;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_FUZZ_BYTES {
        return;
    }
    if let Ok(frame) = std::str::from_utf8(data) {
        let _ = decode_ndjson::<IpcRequest>(frame);
        let _ = decode_ndjson::<IpcEvent>(frame);
    }
});
