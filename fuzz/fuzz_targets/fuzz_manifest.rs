#![no_main]

use aether_protocol::ThemeManifest;
use libfuzzer_sys::fuzz_target;

const MAX_FUZZ_BYTES: usize = 256 * 1024;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_FUZZ_BYTES {
        return;
    }
    if let Ok(text) = std::str::from_utf8(data)
        && let Ok(manifest) = ThemeManifest::from_json_str(text)
    {
        let _ = manifest.validate();
    }
});
