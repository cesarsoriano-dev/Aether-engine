use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontCategory {
    NerdMono,
    UiSans,
    DisplaySerif,
    PixelMono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CuratedFontSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub family_hint: &'static str,
    pub category: FontCategory,
    pub license: &'static str,
    pub archive_format: &'static str,
    pub nerd_font: bool,
    pub verified_url: Option<&'static str>,
    pub verified_sha256: Option<&'static str>,
}

pub const CURATED_FONTS: &[CuratedFontSpec] = &[
    CuratedFontSpec {
        id: "jetbrains-mono-nf",
        name: "JetBrainsMono Nerd Font",
        family_hint: "JetBrainsMono",
        category: FontCategory::NerdMono,
        license: "OFL-1.1",
        archive_format: "tar.xz",
        nerd_font: true,
        verified_url: None,
        verified_sha256: None,
    },
    CuratedFontSpec {
        id: "fira-code-nf",
        name: "FiraCode Nerd Font",
        family_hint: "FiraCode",
        category: FontCategory::NerdMono,
        license: "OFL-1.1",
        archive_format: "tar.xz",
        nerd_font: true,
        verified_url: None,
        verified_sha256: None,
    },
    CuratedFontSpec {
        id: "iosevka-nf",
        name: "Iosevka Nerd Font",
        family_hint: "Iosevka",
        category: FontCategory::NerdMono,
        license: "OFL-1.1",
        archive_format: "tar.xz",
        nerd_font: true,
        verified_url: None,
        verified_sha256: None,
    },
    CuratedFontSpec {
        id: "cascadia-code-nf",
        name: "CaskaydiaCove Nerd Font",
        family_hint: "CaskaydiaCove",
        category: FontCategory::NerdMono,
        license: "OFL-1.1",
        archive_format: "tar.xz",
        nerd_font: true,
        verified_url: None,
        verified_sha256: None,
    },
    CuratedFontSpec {
        id: "maple-mono-nf",
        name: "Maple Mono NF",
        family_hint: "Maple Mono",
        category: FontCategory::NerdMono,
        license: "OFL-1.1",
        archive_format: "zip",
        nerd_font: true,
        verified_url: None,
        verified_sha256: None,
    },
    CuratedFontSpec {
        id: "inter",
        name: "Inter",
        family_hint: "Inter",
        category: FontCategory::UiSans,
        license: "OFL-1.1",
        archive_format: "zip",
        nerd_font: false,
        verified_url: None,
        verified_sha256: None,
    },
    CuratedFontSpec {
        id: "ibm-plex-sans",
        name: "IBM Plex Sans",
        family_hint: "IBM Plex Sans",
        category: FontCategory::UiSans,
        license: "OFL-1.1",
        archive_format: "zip",
        nerd_font: false,
        verified_url: None,
        verified_sha256: None,
    },
    CuratedFontSpec {
        id: "noto-sans",
        name: "Noto Sans",
        family_hint: "Noto Sans",
        category: FontCategory::UiSans,
        license: "OFL-1.1",
        archive_format: "zip",
        nerd_font: false,
        verified_url: None,
        verified_sha256: None,
    },
    CuratedFontSpec {
        id: "playfair-display",
        name: "Playfair Display",
        family_hint: "Playfair Display",
        category: FontCategory::DisplaySerif,
        license: "OFL-1.1",
        archive_format: "zip",
        nerd_font: false,
        verified_url: None,
        verified_sha256: None,
    },
    CuratedFontSpec {
        id: "press-start-2p",
        name: "Press Start 2P",
        family_hint: "Press Start 2P",
        category: FontCategory::PixelMono,
        license: "OFL-1.1",
        archive_format: "zip",
        nerd_font: false,
        verified_url: None,
        verified_sha256: None,
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledFontEntry {
    pub family: String,
    pub styles: Vec<String>,
    pub file_count: u32,
    pub is_nerd_font: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontCatalogStatusEntry {
    pub id: String,
    pub name: String,
    pub family_hint: String,
    pub category: FontCategory,
    pub license: String,
    pub nerd_font: bool,
    pub installed: bool,
    pub downloadable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FontInstallError {
    UnknownFont,
    ChecksumUnavailable,
    ChecksumMismatch { expected: String, actual: String },
    UnsafePath,
    UnsupportedExtension,
    Io(String),
}

impl FontInstallError {
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::UnknownFont => "unknown_font",
            Self::ChecksumUnavailable => "checksum_unavailable",
            Self::ChecksumMismatch { .. } => "checksum_mismatch",
            Self::UnsafePath => "unsafe_path",
            Self::UnsupportedExtension => "unsupported_extension",
            Self::Io(_) => "install_failed",
        }
    }
}

#[must_use]
pub fn find_curated_font(id: &str) -> Option<&'static CuratedFontSpec> {
    let needle = id.trim().to_ascii_lowercase();
    CURATED_FONTS.iter().find(|f| f.id == needle)
}

#[must_use]
pub fn is_nerd_font_family(family: &str) -> bool {
    let lower = family.to_ascii_lowercase();
    lower.contains("nerd font")
        || lower.ends_with(" nfm")
        || lower.ends_with(" nfp")
        || lower.ends_with(" nf")
}

#[must_use]
pub fn parse_fc_list_output(raw: &str) -> Vec<InstalledFontEntry> {
    let mut by_family: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
    for line in raw.lines() {
        let mut parts = line.splitn(3, '|');
        let (Some(fam_raw), Some(style_raw), Some(file_raw)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let primary_family = fam_raw.split(',').next().unwrap_or("").trim();
        let file = file_raw.trim();
        if primary_family.is_empty() || file.is_empty() {
            continue;
        }
        let entry = by_family
            .entry(primary_family.to_owned())
            .or_insert_with(|| (BTreeSet::new(), BTreeSet::new()));
        for st in style_raw.split(',') {
            let trimmed = st.trim();
            if !trimmed.is_empty() {
                entry.0.insert(trimmed.to_owned());
            }
        }
        entry.1.insert(file.to_owned());
    }

    by_family
        .into_iter()
        .map(|(family, (styles, files))| {
            let is_nerd_font = is_nerd_font_family(&family);
            InstalledFontEntry {
                family,
                styles: styles.into_iter().collect(),
                file_count: files.len() as u32,
                is_nerd_font,
            }
        })
        .collect()
}

#[must_use]
pub fn match_curated_fonts(installed: &[InstalledFontEntry]) -> Vec<FontCatalogStatusEntry> {
    CURATED_FONTS
        .iter()
        .map(|spec| {
            let hint = spec.family_hint.to_ascii_lowercase();
            let found = installed.iter().any(|inst| {
                let fam = inst.family.to_ascii_lowercase();
                if spec.nerd_font {
                    fam.contains(&hint) && inst.is_nerd_font
                } else {
                    fam == hint || fam.starts_with(&format!("{hint} "))
                }
            });
            FontCatalogStatusEntry {
                id: spec.id.to_owned(),
                name: spec.name.to_owned(),
                family_hint: spec.family_hint.to_owned(),
                category: spec.category,
                license: spec.license.to_owned(),
                nerd_font: spec.nerd_font,
                installed: found,
                downloadable: spec.verified_url.is_some() && spec.verified_sha256.is_some(),
            }
        })
        .collect()
}

#[must_use]
pub fn resolve_user_fonts_dir(data_home: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(data) = data_home
        && !data.as_os_str().is_empty()
    {
        return Some(data.join("fonts").join("aether"));
    }
    home.filter(|h| !h.as_os_str().is_empty())
        .map(|h| h.join(".local").join("share").join("fonts").join("aether"))
}

#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn is_safe_font_filename(name: &str) -> bool {
    let trimmed = name.trim();
    !(trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.starts_with('.')
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\'))
}

fn has_supported_font_extension(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".ttf") || lower.ends_with(".otf") || lower.ends_with(".woff2")
}

pub fn install_verified_font_file(
    fonts_root: &Path,
    font_id: &str,
    filename: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<PathBuf, FontInstallError> {
    if !crate::store::validate_store_theme_id(font_id) || !is_safe_font_filename(filename) {
        return Err(FontInstallError::UnsafePath);
    }
    if !has_supported_font_extension(filename) {
        return Err(FontInstallError::UnsupportedExtension);
    }
    let actual = sha256_hex(bytes);
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if expected.len() != 64 || actual != expected {
        return Err(FontInstallError::ChecksumMismatch { expected, actual });
    }

    fs::create_dir_all(fonts_root).map_err(|e| FontInstallError::Io(e.to_string()))?;
    let canonical_root = fonts_root
        .canonicalize()
        .map_err(|e| FontInstallError::Io(e.to_string()))?;
    let pack_dir = canonical_root.join(font_id);
    if let Ok(meta) = fs::symlink_metadata(&pack_dir)
        && meta.file_type().is_symlink()
    {
        return Err(FontInstallError::UnsafePath);
    }
    fs::create_dir_all(&pack_dir).map_err(|e| FontInstallError::Io(e.to_string()))?;
    let canonical_pack = pack_dir
        .canonicalize()
        .map_err(|e| FontInstallError::Io(e.to_string()))?;
    if canonical_pack.parent() != Some(canonical_root.as_path()) {
        return Err(FontInstallError::UnsafePath);
    }

    let dest = canonical_pack.join(filename);
    if let Ok(meta) = fs::symlink_metadata(&dest)
        && meta.file_type().is_symlink()
    {
        return Err(FontInstallError::UnsafePath);
    }
    fs::write(&dest, bytes).map_err(|e| FontInstallError::Io(e.to_string()))?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parses_fc_list_deduplicates_and_matches_curated_fonts() {
        let fixture = "\
JetBrainsMono Nerd Font Propo,JetBrainsMono NFP|Regular|/home/u/.local/share/fonts/JB-Reg.ttf
JetBrainsMono Nerd Font Propo,JetBrainsMono NFP|Bold|/home/u/.local/share/fonts/JB-Bold.ttf
Noto Sans|Regular|/usr/share/fonts/noto/NotoSans-Regular.ttf
malformed-line-without-pipes
|Regular|/tmp/empty-fam.ttf
";
        let installed = parse_fc_list_output(fixture);
        assert_eq!(installed.len(), 2);
        let jb = installed
            .iter()
            .find(|f| f.family.starts_with("JetBrainsMono"));
        assert!(jb.is_some());
        assert_eq!(jb.map(|f| f.file_count), Some(2));
        assert_eq!(jb.map(|f| f.is_nerd_font), Some(true));

        let catalog = match_curated_fonts(&installed);
        assert!(
            catalog
                .iter()
                .any(|c| c.id == "jetbrains-mono-nf" && c.installed)
        );
        assert!(catalog.iter().any(|c| c.id == "noto-sans" && c.installed));
        assert!(
            catalog
                .iter()
                .any(|c| c.id == "fira-code-nf" && !c.installed)
        );
    }

    #[cfg(unix)]
    #[test]
    fn verifies_sha256_and_blocks_traversal_and_symlinks() {
        let (Ok(tmp), Ok(outside)) = (tempdir(), tempdir()) else {
            return;
        };
        let fonts_root = tmp.path().join("fonts");
        let payload = b"fake-ttf-bytes";
        let good_sha = sha256_hex(payload);

        let installed = install_verified_font_file(
            &fonts_root,
            "jetbrains-mono-nf",
            "JetBrainsMono-Regular.ttf",
            payload,
            &good_sha,
        );
        assert!(installed.is_ok());

        let bad_sha = install_verified_font_file(
            &fonts_root,
            "jetbrains-mono-nf",
            "Bad.ttf",
            payload,
            &"0".repeat(64),
        );
        assert!(matches!(
            bad_sha,
            Err(FontInstallError::ChecksumMismatch { .. })
        ));

        assert_eq!(
            install_verified_font_file(&fonts_root, "../escape", "a.ttf", payload, &good_sha),
            Err(FontInstallError::UnsafePath)
        );
        assert_eq!(
            install_verified_font_file(
                &fonts_root,
                "jetbrains-mono-nf",
                "../a.ttf",
                payload,
                &good_sha
            ),
            Err(FontInstallError::UnsafePath)
        );
        assert_eq!(
            install_verified_font_file(
                &fonts_root,
                "jetbrains-mono-nf",
                "evil.sh",
                payload,
                &good_sha
            ),
            Err(FontInstallError::UnsupportedExtension)
        );

        assert!(std::os::unix::fs::symlink(outside.path(), fonts_root.join("evil-link")).is_ok());
        assert_eq!(
            install_verified_font_file(&fonts_root, "evil-link", "a.ttf", payload, &good_sha),
            Err(FontInstallError::UnsafePath)
        );
    }
}
