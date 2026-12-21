use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::CustomShaderId;

pub const MAX_CUSTOM_BAR_SHADER_BYTES: u64 = 512 * 1024;
const SHADER_SUFFIX: &str = ".frag.qsb";

#[must_use]
pub fn resolve_custom_bar_effects_dir(config_home: &Path) -> PathBuf {
    config_home.join("aether").join("bar-effects")
}

#[must_use]
pub fn discover_custom_bar_shaders_in(dir: &Path) -> Vec<(CustomShaderId, PathBuf)> {
    let Ok(dir_meta) = fs::symlink_metadata(dir) else {
        return Vec::new();
    };
    if dir_meta.file_type().is_symlink() || !dir_meta.file_type().is_dir() {
        return Vec::new();
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink()
            || !meta.file_type().is_file()
            || meta.len() == 0
            || meta.len() > MAX_CUSTOM_BAR_SHADER_BYTES
        {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some(stem) = name.strip_suffix(SHADER_SUFFIX) else {
            continue;
        };
        let Ok(id) = CustomShaderId::new(stem) else {
            continue;
        };
        let canonical = fs::canonicalize(&path).unwrap_or(path);
        found.push((id, canonical));
    }

    found.sort_by(|left, right| left.0.cmp(&right.0));
    found
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::{MAX_CUSTOM_BAR_SHADER_BYTES, discover_custom_bar_shaders_in};

    #[test]
    fn discovers_valid_qsb_and_rejects_symlinks_oversized_and_bad_names()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let fx_dir = dir.path();
        fs::write(fx_dir.join("aurora-wave.frag.qsb"), b"QSB-VALID")?;
        fs::write(fx_dir.join("BadName.frag.qsb"), b"QSB-BAD")?;
        fs::write(fx_dir.join("empty.frag.qsb"), b"")?;
        fs::write(
            fx_dir.join("too-big.frag.qsb"),
            vec![1u8; (MAX_CUSTOM_BAR_SHADER_BYTES as usize) + 1],
        )?;
        let external = dir.path().join("external.qsb");
        fs::write(&external, b"QSB-SYMLINK")?;
        std::os::unix::fs::symlink(&external, fx_dir.join("linked-fx.frag.qsb"))?;

        let discovered = discover_custom_bar_shaders_in(fx_dir);
        assert_eq!(discovered.len(), 1);
        assert_eq!(discovered[0].0.as_str(), "aurora-wave");
        Ok(())
    }
}
