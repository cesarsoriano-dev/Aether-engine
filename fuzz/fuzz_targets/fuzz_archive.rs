#![no_main]

use aether_core::{sha256_hex, verify_and_unpack_with_limits};
use libfuzzer_sys::fuzz_target;

const MAX_FUZZ_BYTES: usize = 256 * 1024;
const MAX_UNCOMPRESSED_BYTES: u64 = 1024 * 1024;
const MAX_FILE_COUNT: usize = 32;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_FUZZ_BYTES {
        return;
    }
    let digest = sha256_hex(data);
    let _ = verify_and_unpack_with_limits(data, &digest, MAX_UNCOMPRESSED_BYTES, MAX_FILE_COUNT);
});
