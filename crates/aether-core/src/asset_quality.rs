use aether_protocol::AssetQualityProfile;

const BYTES_PER_MIB: u64 = 1024 * 1024;
pub const LITE_TARGET_THEME_MIB: u32 = 8;
pub const ULTRA_TARGET_THEME_MIB: u32 = 26;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssetQualitySpec {
    pub profile: AssetQualityProfile,
    pub max_width_px: u32,
    pub max_height_px: u32,
    pub target_theme_mib: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetVariantCandidate {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub size_bytes: u64,
}

#[must_use]
pub const fn asset_quality_spec(profile: AssetQualityProfile) -> AssetQualitySpec {
    match profile {
        AssetQualityProfile::Lite => AssetQualitySpec {
            profile,
            max_width_px: 1920,
            max_height_px: 1080,
            target_theme_mib: LITE_TARGET_THEME_MIB,
        },
        AssetQualityProfile::Ultra => AssetQualitySpec {
            profile,
            max_width_px: 3840,
            max_height_px: 2160,
            target_theme_mib: ULTRA_TARGET_THEME_MIB,
        },
    }
}

#[must_use]
pub fn parse_asset_quality_profile(raw: &str) -> Option<AssetQualityProfile> {
    match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "lite" | "1080p" | "lite_1080p" => Some(AssetQualityProfile::Lite),
        "ultra" | "4k" | "ultra_4k" => Some(AssetQualityProfile::Ultra),
        _ => None,
    }
}

#[must_use]
pub const fn estimate_profile_footprint_mib(profile: AssetQualityProfile, theme_count: u32) -> u64 {
    let per_theme = asset_quality_spec(profile).target_theme_mib as u64;
    per_theme.saturating_mul(theme_count as u64)
}

#[must_use]
pub const fn estimate_profile_footprint_bytes(
    profile: AssetQualityProfile,
    theme_count: u32,
) -> u64 {
    estimate_profile_footprint_mib(profile, theme_count).saturating_mul(BYTES_PER_MIB)
}

#[must_use]
pub fn select_asset_for_profile(
    profile: AssetQualityProfile,
    candidates: &[AssetVariantCandidate],
    display_width: u32,
    display_height: u32,
) -> Option<AssetVariantCandidate> {
    if candidates.is_empty() {
        return None;
    }
    if candidates.len() == 1 {
        return candidates.first().cloned();
    }
    let spec = asset_quality_spec(profile);
    let target_w = match profile {
        AssetQualityProfile::Lite => spec.max_width_px.min(display_width.max(1280)),
        AssetQualityProfile::Ultra => spec.max_width_px.max(display_width),
    };
    let target_h = match profile {
        AssetQualityProfile::Lite => spec.max_height_px.min(display_height.max(720)),
        AssetQualityProfile::Ultra => spec.max_height_px.max(display_height),
    };

    match profile {
        AssetQualityProfile::Lite => {
            let mut within: Vec<&AssetVariantCandidate> = candidates
                .iter()
                .filter(|c| c.width <= target_w && c.height <= target_h)
                .collect();
            if !within.is_empty() {
                within.sort_by(|a, b| {
                    b.width
                        .saturating_mul(b.height)
                        .cmp(&a.width.saturating_mul(a.height))
                        .then_with(|| a.size_bytes.cmp(&b.size_bytes))
                        .then_with(|| a.path.cmp(&b.path))
                });
                return within.first().copied().cloned();
            }
            candidates
                .iter()
                .min_by(|a, b| {
                    a.size_bytes
                        .cmp(&b.size_bytes)
                        .then_with(|| a.width.cmp(&b.width))
                        .then_with(|| a.path.cmp(&b.path))
                })
                .cloned()
        }
        AssetQualityProfile::Ultra => candidates
            .iter()
            .max_by(|a, b| {
                let a_pixels = u64::from(a.width.min(target_w)) * u64::from(a.height.min(target_h));
                let b_pixels = u64::from(b.width.min(target_w)) * u64::from(b.height.min(target_h));
                a_pixels
                    .cmp(&b_pixels)
                    .then_with(|| a.size_bytes.cmp(&b.size_bytes))
                    .then_with(|| b.path.cmp(&a.path))
            })
            .cloned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variant(path: &str, w: u32, h: u32, mib: u64) -> AssetVariantCandidate {
        AssetVariantCandidate {
            path: path.to_owned(),
            width: w,
            height: h,
            size_bytes: mib * BYTES_PER_MIB,
        }
    }

    #[test]
    fn selects_lite_vs_ultra_and_falls_back_on_single_variant() {
        let single = vec![variant("wall/only.webp", 2560, 1440, 12)];
        assert_eq!(
            select_asset_for_profile(AssetQualityProfile::Lite, &single, 1920, 1080)
                .map(|c| c.path),
            Some("wall/only.webp".to_owned())
        );

        let variants = vec![
            variant("wall/1080p.webp", 1920, 1080, 6),
            variant("wall/4k.webp", 3840, 2160, 24),
        ];
        assert_eq!(
            select_asset_for_profile(AssetQualityProfile::Lite, &variants, 3840, 2160)
                .map(|c| c.path),
            Some("wall/1080p.webp".to_owned())
        );
        assert_eq!(
            select_asset_for_profile(AssetQualityProfile::Ultra, &variants, 3840, 2160)
                .map(|c| c.path),
            Some("wall/4k.webp".to_owned())
        );
    }

    #[test]
    fn computes_catalog_estimates_and_parses_aliases() {
        assert_eq!(
            parse_asset_quality_profile("lite_1080p"),
            Some(AssetQualityProfile::Lite)
        );
        assert_eq!(
            parse_asset_quality_profile("4k"),
            Some(AssetQualityProfile::Ultra)
        );
        assert!(parse_asset_quality_profile("bogus").is_none());
        assert_eq!(
            estimate_profile_footprint_mib(AssetQualityProfile::Lite, 50),
            400
        );
        assert_eq!(
            estimate_profile_footprint_mib(AssetQualityProfile::Ultra, 50),
            1300
        );
    }
}
