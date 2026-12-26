use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::mirror_pool::{MirrorUrlPolicy, validate_mirror_id, validate_mirror_url};
use crate::signing::{
    OFFICIAL_ED25519_PUBLIC_KEY_HEX, TrustedPublicKey, verify_signed_registry_bytes,
};
use crate::storage::write_atomic_with_mode;
use crate::theme_catalog::{ThemeRegistry, parse_theme_registry_str};

pub const TRUSTED_REGISTRIES_SCHEMA_VERSION: u32 = 1;
pub const OFFICIAL_REGISTRY_ID: &str = "official";
pub const MAX_TRUSTED_REGISTRIES: usize = 32;
pub const MAX_REGISTRY_INDEX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TRUSTED_REGISTRIES_CONFIG_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegistryTrustState {
    #[default]
    Enabled,
    Disabled,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrustedRegistryEntry {
    pub id: String,
    pub display_name: String,
    pub base_url: String,
    pub public_key_encoded: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at_unix: Option<u64>,
    pub state: RegistryTrustState,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrustedRegistriesConfig {
    pub schema_version: u32,
    pub registries: Vec<TrustedRegistryEntry>,
}

impl TrustedRegistriesConfig {
    pub fn from_single_official(
        base_url: &str,
        public_key_override: Option<&str>,
        url_policy: MirrorUrlPolicy,
    ) -> Result<Self, CoreError> {
        let raw_key = public_key_override
            .or(OFFICIAL_ED25519_PUBLIC_KEY_HEX)
            .ok_or(CoreError::NoTrustedPublicKeyConfigured)?;
        let key = TrustedPublicKey::parse_encoded(raw_key)?;
        let config = Self {
            schema_version: TRUSTED_REGISTRIES_SCHEMA_VERSION,
            registries: vec![TrustedRegistryEntry {
                id: OFFICIAL_REGISTRY_ID.to_owned(),
                display_name: "Official Aether Registry".to_owned(),
                base_url: base_url.to_owned(),
                public_key_encoded: key.to_hex(),
                expires_at_unix: None,
                state: RegistryTrustState::Enabled,
            }],
        };
        validate_trusted_registries_config(&config, url_policy)?;
        Ok(config)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedCommunityRegistry {
    pub registry_id: String,
    pub public_key_hex: String,
    pub registry: ThemeRegistry,
}

pub fn validate_trusted_registries_config(
    config: &TrustedRegistriesConfig,
    url_policy: MirrorUrlPolicy,
) -> Result<(), CoreError> {
    if config.schema_version != TRUSTED_REGISTRIES_SCHEMA_VERSION {
        return Err(CoreError::CatalogError(format!(
            "unsupported trusted registries schema version {}",
            config.schema_version
        )));
    }
    if config.registries.len() > MAX_TRUSTED_REGISTRIES {
        return Err(CoreError::CatalogError(format!(
            "trusted registries count exceeds maximum ({MAX_TRUSTED_REGISTRIES})"
        )));
    }
    let mut seen_ids = BTreeSet::new();
    for entry in &config.registries {
        validate_mirror_id(&entry.id)?;
        if !seen_ids.insert(entry.id.as_str()) {
            return Err(CoreError::CatalogError(format!(
                "duplicate trusted registry id '{}'",
                entry.id
            )));
        }
        validate_mirror_url(&entry.base_url, url_policy)?;
        TrustedPublicKey::parse_encoded(&entry.public_key_encoded)?;
    }
    Ok(())
}

pub fn load_trusted_registries_config(
    path: &Path,
    url_policy: MirrorUrlPolicy,
) -> Result<TrustedRegistriesConfig, CoreError> {
    let meta = fs::symlink_metadata(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(CoreError::CatalogError(format!(
            "trusted registries config must be a regular non-symlink file: {}",
            path.display()
        )));
    }
    if meta.len() > MAX_TRUSTED_REGISTRIES_CONFIG_BYTES {
        return Err(CoreError::CatalogError(format!(
            "trusted registries config exceeds maximum size of {MAX_TRUSTED_REGISTRIES_CONFIG_BYTES} bytes"
        )));
    }
    let raw = fs::read_to_string(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let config: TrustedRegistriesConfig = serde_json::from_str(&raw).map_err(|err| {
        CoreError::CatalogError(format!("invalid trusted registries JSON: {err}"))
    })?;
    validate_trusted_registries_config(&config, url_policy)?;
    Ok(config)
}

pub fn save_trusted_registries_config_atomic(
    path: &Path,
    config: &TrustedRegistriesConfig,
    url_policy: MirrorUrlPolicy,
) -> Result<(), CoreError> {
    validate_trusted_registries_config(config, url_policy)?;
    let bytes = serde_json::to_vec_pretty(config)
        .map_err(|err| CoreError::CatalogError(format!("failed serializing registries: {err}")))?;
    write_atomic_with_mode(path, &bytes, 0o600)
}

pub fn load_or_single_official_compat(
    config_path: &Path,
    official_base_url: &str,
    official_key_override: Option<&str>,
    url_policy: MirrorUrlPolicy,
) -> Result<TrustedRegistriesConfig, CoreError> {
    match fs::symlink_metadata(config_path) {
        Ok(_) => load_trusted_registries_config(config_path, url_policy),
        Err(err) if err.kind() == ErrorKind::NotFound => {
            TrustedRegistriesConfig::from_single_official(
                official_base_url,
                official_key_override,
                url_policy,
            )
        }
        Err(source) => Err(CoreError::Io {
            path: config_path.to_path_buf(),
            source,
        }),
    }
}

pub fn verify_registry_index_for_id(
    config: &TrustedRegistriesConfig,
    registry_id: &str,
    index_bytes: &[u8],
    signature_text: &str,
    now_unix_secs: u64,
) -> Result<VerifiedCommunityRegistry, CoreError> {
    if index_bytes.len() > MAX_REGISTRY_INDEX_BYTES {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "registry index exceeds maximum size of {MAX_REGISTRY_INDEX_BYTES} bytes"
        )));
    }
    let entry = config
        .registries
        .iter()
        .find(|item| item.id == registry_id)
        .ok_or_else(|| {
            CoreError::CatalogError(format!("unknown trusted registry '{registry_id}'"))
        })?;
    if matches!(entry.state, RegistryTrustState::Disabled) {
        return Err(CoreError::CatalogError(format!(
            "trusted registry '{registry_id}' is disabled"
        )));
    }
    if let Some(expires_at) = entry.expires_at_unix
        && now_unix_secs >= expires_at
    {
        return Err(CoreError::SignatureVerificationFailed(format!(
            "trusted registry '{registry_id}' key expired at unix timestamp {expires_at}"
        )));
    }
    if signature_text.trim().is_empty() {
        return Err(CoreError::MissingSignature(format!(
            "missing Ed25519 signature for registry '{registry_id}'"
        )));
    }

    let pinned_key = TrustedPublicKey::parse_encoded(&entry.public_key_encoded)?;
    verify_signed_registry_bytes(index_bytes, signature_text, &pinned_key)?;

    let text = std::str::from_utf8(index_bytes)
        .map_err(|_| CoreError::CatalogError("registry index is not valid UTF-8".to_owned()))?;
    let registry = parse_theme_registry_str(text)?;
    Ok(VerifiedCommunityRegistry {
        registry_id: entry.id.clone(),
        public_key_hex: pinned_key.to_hex(),
        registry,
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use crate::signing::Ed25519SecretSeed;

    use super::*;

    fn sample_registry_json(theme_id: &str) -> Vec<u8> {
        format!(
            r##"{{
  "registry_version": 1,
  "themes": [
    {{
      "id": "{theme_id}",
      "name": "Sample Theme",
      "author": "aether",
      "version": "1.0.0",
      "mode": "dark",
      "seed_hex": "#4f7cac",
      "color_strategy": "oklch_apca",
      "manifest_path": "themes/{theme_id}/manifest.json",
      "default_wallpaper": "wallpapers/main.png"
    }}
  ]
}}"##
        )
        .into_bytes()
    }

    fn build_two_registry_fixture() -> (
        Ed25519SecretSeed,
        Ed25519SecretSeed,
        TrustedRegistriesConfig,
    ) {
        let seed_a = Ed25519SecretSeed::from_bytes([11u8; 32]);
        let seed_b = Ed25519SecretSeed::from_bytes([22u8; 32]);
        let config = TrustedRegistriesConfig {
            schema_version: TRUSTED_REGISTRIES_SCHEMA_VERSION,
            registries: vec![
                TrustedRegistryEntry {
                    id: "official".to_owned(),
                    display_name: "Official".to_owned(),
                    base_url: "https://registry.aether.example/official".to_owned(),
                    public_key_encoded: seed_a.public_key().to_hex(),
                    expires_at_unix: Some(2_000),
                    state: RegistryTrustState::Enabled,
                },
                TrustedRegistryEntry {
                    id: "community-nord".to_owned(),
                    display_name: "Community Nord".to_owned(),
                    base_url: "https://community.example.org/aether".to_owned(),
                    public_key_encoded: seed_b.public_key().to_base64(),
                    expires_at_unix: Some(3_000),
                    state: RegistryTrustState::Enabled,
                },
            ],
        };
        (seed_a, seed_b, config)
    }

    #[test]
    fn verifies_two_distinct_trusted_registries_with_separate_keypairs() -> Result<(), CoreError> {
        let (seed_a, seed_b, config) = build_two_registry_fixture();
        validate_trusted_registries_config(&config, MirrorUrlPolicy::ProductionHttpsOnly)?;

        let idx_a = sample_registry_json("evergreen");
        let sig_a = seed_a.sign_bytes(&idx_a).to_sig_file_text();
        let ver_a = verify_registry_index_for_id(&config, "official", &idx_a, &sig_a, 1_500)?;
        assert_eq!(ver_a.registry_id, "official");
        assert_eq!(ver_a.public_key_hex, seed_a.public_key().to_hex());

        let idx_b = sample_registry_json("frost-peak");
        let sig_b = seed_b.sign_bytes(&idx_b).to_sig_file_text();
        let ver_b = verify_registry_index_for_id(&config, "community-nord", &idx_b, &sig_b, 1_500)?;
        assert_eq!(ver_b.registry_id, "community-nord");
        assert_eq!(ver_b.registry.themes.len(), 1);
        Ok(())
    }

    #[test]
    fn rejects_cross_registry_key_confusion() {
        let (seed_a, _seed_b, config) = build_two_registry_fixture();
        let idx = sample_registry_json("spoofed");
        let sig_from_a = seed_a.sign_bytes(&idx).to_sig_file_text();
        let err = verify_registry_index_for_id(&config, "community-nord", &idx, &sig_from_a, 1_500);
        assert!(matches!(
            err,
            Err(CoreError::SignatureVerificationFailed(_))
        ));
    }

    #[test]
    fn rejects_tampered_index_missing_signature_and_expired_key() {
        let (seed_a, _seed_b, config) = build_two_registry_fixture();
        let idx = sample_registry_json("evergreen");
        let sig = seed_a.sign_bytes(&idx).to_sig_file_text();

        let mut tampered = idx.clone();
        if let Some(last) = tampered.last_mut() {
            *last = b' ';
        }
        assert!(matches!(
            verify_registry_index_for_id(&config, "official", &tampered, &sig, 1_500),
            Err(CoreError::SignatureVerificationFailed(_))
        ));
        assert!(matches!(
            verify_registry_index_for_id(&config, "official", &idx, "   ", 1_500),
            Err(CoreError::MissingSignature(_))
        ));
        assert!(matches!(
            verify_registry_index_for_id(&config, "official", &idx, &sig, 2_000),
            Err(CoreError::SignatureVerificationFailed(_))
        ));
    }

    #[test]
    fn persists_atomically_0600_and_supports_single_official_compat()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let cfg_path = tmp.path().join("trusted_registries.json");
        let seed = Ed25519SecretSeed::from_bytes([33u8; 32]);
        let key_hex = seed.public_key().to_hex();

        let compat = load_or_single_official_compat(
            &cfg_path,
            "https://registry.aether.example/official",
            Some(&key_hex),
            MirrorUrlPolicy::ProductionHttpsOnly,
        )?;
        assert_eq!(compat.registries.len(), 1);
        assert_eq!(compat.registries[0].id, OFFICIAL_REGISTRY_ID);

        save_trusted_registries_config_atomic(
            &cfg_path,
            &compat,
            MirrorUrlPolicy::ProductionHttpsOnly,
        )?;
        let mode = fs::metadata(&cfg_path)?.permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let reloaded =
            load_trusted_registries_config(&cfg_path, MirrorUrlPolicy::ProductionHttpsOnly)?;
        assert_eq!(reloaded, compat);

        let mut disabled = reloaded;
        disabled.registries[0].state = RegistryTrustState::Disabled;
        let idx = sample_registry_json("evergreen");
        let sig = seed.sign_bytes(&idx).to_sig_file_text();
        let err = verify_registry_index_for_id(&disabled, OFFICIAL_REGISTRY_ID, &idx, &sig, 1_000)
            .err()
            .map(|e| e.to_string());
        assert!(err.as_deref().is_some_and(|m| m.contains("disabled")));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_trusted_registries_config() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let target = tmp.path().join("real.json");
        let link = tmp.path().join("link.json");
        fs::write(&target, "{}")?;
        std::os::unix::fs::symlink(&target, &link)?;
        let err = load_trusted_registries_config(&link, MirrorUrlPolicy::ProductionHttpsOnly)
            .err()
            .map(|e| e.to_string());
        assert!(err.as_deref().is_some_and(|m| m.contains("symlink")));
        Ok(())
    }
}
