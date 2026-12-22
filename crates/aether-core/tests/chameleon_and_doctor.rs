use std::fs;
use std::path::PathBuf;

use aether_core::{
    ChameleonModeRequest, ChameleonRequest, CoreError, Dimensions, MIN_APCA_BASE_TEXT,
    MIN_APCA_SYNTAX_TOKEN, RgbImage, audit_theme_directory, derive_chameleon_theme_id, encode_png,
    generate_chameleon_theme, humanize_theme_name, write_atomic,
};
use aether_protocol::{PaletteHarmony, ThemeManifest, ThemeMode};
use tempfile::tempdir;

fn make_gradient_png(width: u32, height: u32, bright: bool) -> Result<Vec<u8>, CoreError> {
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            let r = if bright {
                200u8.saturating_add(((x * 40) / width.max(1)) as u8)
            } else {
                18u8.saturating_add(((x * 48) / width.max(1)) as u8)
            };
            let g = if bright {
                185u8.saturating_add(((y * 50) / height.max(1)) as u8)
            } else {
                32u8.saturating_add(((y * 80) / height.max(1)) as u8)
            };
            let b = if bright {
                165u8.saturating_add(((x * 35) / width.max(1)) as u8)
            } else {
                72u8.saturating_add(((x * 90) / width.max(1)) as u8)
            };
            pixels.extend_from_slice(&[r, g, b]);
        }
    }
    let image = RgbImage::new(Dimensions::new(width, height)?, pixels)?;
    encode_png(&image)
}

#[test]
fn chameleon_generates_verified_dark_and_light_themes_under_100ms() -> Result<(), CoreError> {
    let tmp = tempdir().map_err(|source| CoreError::Io {
        path: PathBuf::from("tempdir"),
        source,
    })?;
    let dark_img = tmp.path().join("Midnight Ocean.png");
    let light_img = tmp.path().join("Warm Paper.png");
    write_atomic(&dark_img, &make_gradient_png(160, 90, false)?)?;
    write_atomic(&light_img, &make_gradient_png(160, 90, true)?)?;

    let dark_id = derive_chameleon_theme_id(&dark_img)?;
    assert_eq!(dark_id.as_str(), "chameleon-midnight-ocean");
    assert_eq!(humanize_theme_name(&dark_id), "Chameleon Midnight Ocean");

    let themes_out = tmp.path().join("themes");
    let dark_res = generate_chameleon_theme(&ChameleonRequest {
        image_path: dark_img,
        theme_id: dark_id.clone(),
        name: "Chameleon Midnight Ocean".to_owned(),
        mode: ChameleonModeRequest::Auto,
        harmony: PaletteHarmony::Analogous,
        output_themes_dir: themes_out.clone(),
        dry_run: false,
    })?;
    assert_eq!(dark_res.mode, ThemeMode::Dark);
    assert!(dark_res.wrote_files);
    assert!(dark_res.apca.passes);
    assert!(dark_res.apca.base_text_lc >= MIN_APCA_BASE_TEXT);
    assert!(dark_res.apca.min_syntax_lc >= MIN_APCA_SYNTAX_TOKEN);
    assert!(dark_res.elapsed_ms < 100.0);

    let manifest_raw =
        fs::read_to_string(dark_res.theme_dir.join("manifest.json")).map_err(|source| {
            CoreError::Io {
                path: dark_res.theme_dir.join("manifest.json"),
                source,
            }
        })?;
    let parsed = ThemeManifest::from_json_str(&manifest_raw)?;
    assert_eq!(parsed.id, dark_id);
    assert!(dark_res.theme_dir.join("palette_m3.json").is_file());
    let audit = audit_theme_directory(&dark_res.theme_dir)?;
    assert!(audit.passes_apca);

    let light_id = derive_chameleon_theme_id(&light_img)?;
    let light_dry = generate_chameleon_theme(&ChameleonRequest {
        image_path: light_img,
        theme_id: light_id,
        name: "Chameleon Warm Paper".to_owned(),
        mode: ChameleonModeRequest::Auto,
        harmony: PaletteHarmony::Complementary,
        output_themes_dir: themes_out,
        dry_run: true,
    })?;
    assert_eq!(light_dry.mode, ThemeMode::Light);
    assert!(!light_dry.wrote_files);
    assert!(!light_dry.theme_dir.exists());
    assert!(light_dry.apca.passes);
    assert!(light_dry.elapsed_ms < 100.0);
    Ok(())
}
