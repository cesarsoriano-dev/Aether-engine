use std::fmt;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use zeroize::Zeroizing;

use crate::error::CoreError;
use crate::storage::{write_atomic, write_atomic_with_mode};

pub const OFFICIAL_ED25519_PUBLIC_KEY_HEX: Option<&str> = None;
pub const DEV_PUBLIC_KEY_ENV: &str = "AETHER_DEV_PUBLIC_KEY";
pub const SIGNING_KEY_ENV: &str = "AETHER_SIGNING_KEY";

const ED25519_KEY_LEN: usize = 32;
const ED25519_SIGNATURE_LEN: usize = 64;

#[derive(Clone, PartialEq, Eq)]
pub struct TrustedPublicKey {
    verifying_key: VerifyingKey,
}

impl fmt::Debug for TrustedPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TrustedPublicKey")
            .field("hex", &self.to_hex())
            .finish()
    }
}

impl TrustedPublicKey {
    pub fn from_bytes(bytes: &[u8; ED25519_KEY_LEN]) -> Result<Self, CoreError> {
        let verifying_key = VerifyingKey::from_bytes(bytes)
            .map_err(|err| CoreError::InvalidPublicKey(err.to_string()))?;
        Ok(Self { verifying_key })
    }

    pub fn parse_encoded(raw: &str) -> Result<Self, CoreError> {
        let bytes =
            decode_fixed_encoded::<ED25519_KEY_LEN>(raw).map_err(CoreError::InvalidPublicKey)?;
        Self::from_bytes(&bytes)
    }

    #[must_use]
    pub fn to_bytes(&self) -> [u8; ED25519_KEY_LEN] {
        self.verifying_key.to_bytes()
    }

    #[must_use]
    pub fn to_hex(&self) -> String {
        encode_hex_lower(&self.to_bytes())
    }

    #[must_use]
    pub fn to_base64(&self) -> String {
        STANDARD.encode(self.to_bytes())
    }

    #[must_use]
    pub(crate) fn verifying_key(&self) -> &VerifyingKey {
        &self.verifying_key
    }
}

pub struct Ed25519SecretSeed {
    seed: Zeroizing<[u8; ED25519_KEY_LEN]>,
}

impl fmt::Debug for Ed25519SecretSeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Ed25519SecretSeed([REDACTED])")
    }
}

impl Ed25519SecretSeed {
    pub fn generate_from_os_random() -> Result<Self, CoreError> {
        let mut seed = Zeroizing::new([0u8; ED25519_KEY_LEN]);
        let mut urandom = File::open("/dev/urandom").map_err(|source| CoreError::Io {
            path: Path::new("/dev/urandom").to_path_buf(),
            source,
        })?;
        urandom
            .read_exact(seed.as_mut())
            .map_err(|source| CoreError::Io {
                path: Path::new("/dev/urandom").to_path_buf(),
                source,
            })?;
        Ok(Self { seed })
    }

    #[must_use]
    pub fn from_bytes(bytes: [u8; ED25519_KEY_LEN]) -> Self {
        Self {
            seed: Zeroizing::new(bytes),
        }
    }

    pub fn parse_encoded(raw: &str) -> Result<Self, CoreError> {
        let bytes =
            decode_fixed_encoded::<ED25519_KEY_LEN>(raw).map_err(CoreError::InvalidPrivateKey)?;
        Ok(Self::from_bytes(bytes))
    }

    pub fn read_from_file(path: &Path) -> Result<Self, CoreError> {
        let raw = Zeroizing::new(fs::read_to_string(path).map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?);
        Self::parse_encoded(raw.as_str())
    }

    pub fn write_secret_file_0600(&self, path: &Path) -> Result<(), CoreError> {
        let encoded = Zeroizing::new(format!("{}\n", encode_hex_lower(self.seed.as_ref())));
        write_atomic_with_mode(path, encoded.as_bytes(), 0o600)
    }

    #[must_use]
    pub fn public_key(&self) -> TrustedPublicKey {
        let signing = SigningKey::from_bytes(&self.seed);
        TrustedPublicKey {
            verifying_key: signing.verifying_key(),
        }
    }

    #[must_use]
    pub fn sign_bytes(&self, payload: &[u8]) -> Ed25519DetachedSignature {
        let signing = SigningKey::from_bytes(&self.seed);
        let signature = signing.sign(payload);
        Ed25519DetachedSignature { signature }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ed25519DetachedSignature {
    signature: Signature,
}

impl Ed25519DetachedSignature {
    #[must_use]
    pub fn from_bytes(bytes: &[u8; ED25519_SIGNATURE_LEN]) -> Self {
        Self {
            signature: Signature::from_bytes(bytes),
        }
    }

    pub fn parse_encoded(raw: &str) -> Result<Self, CoreError> {
        let bytes = decode_fixed_encoded::<ED25519_SIGNATURE_LEN>(raw)
            .map_err(CoreError::InvalidSignatureFormat)?;
        Ok(Self::from_bytes(&bytes))
    }

    #[must_use]
    pub fn to_bytes(&self) -> [u8; ED25519_SIGNATURE_LEN] {
        self.signature.to_bytes()
    }

    #[must_use]
    pub fn to_hex(&self) -> String {
        encode_hex_lower(&self.to_bytes())
    }

    #[must_use]
    pub fn to_base64(&self) -> String {
        STANDARD.encode(self.to_bytes())
    }

    #[must_use]
    pub fn to_sig_file_text(&self) -> String {
        format!("{}\n", self.to_hex())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum SignaturePolicy<'a> {
    RequireValid {
        public_key: &'a TrustedPublicKey,
        signature_text: &'a str,
    },
    AllowUnsignedDev,
}

pub fn resolve_trusted_public_key(
    explicit_override: Option<&str>,
) -> Result<TrustedPublicKey, CoreError> {
    if let Some(raw) = explicit_override {
        return TrustedPublicKey::parse_encoded(raw);
    }
    if let Some(official) = OFFICIAL_ED25519_PUBLIC_KEY_HEX {
        return TrustedPublicKey::parse_encoded(official);
    }
    if let Ok(env_key) = std::env::var(DEV_PUBLIC_KEY_ENV)
        && !env_key.trim().is_empty()
    {
        return TrustedPublicKey::parse_encoded(&env_key);
    }
    Err(CoreError::NoTrustedPublicKeyConfigured)
}

pub fn verify_detached_signature(
    payload: &[u8],
    signature_text: &str,
    public_key: &TrustedPublicKey,
) -> Result<(), CoreError> {
    let trimmed = signature_text.trim();
    if trimmed.is_empty() {
        return Err(CoreError::MissingSignature(
            "detached Ed25519 signature is empty".to_owned(),
        ));
    }
    let parsed = Ed25519DetachedSignature::parse_encoded(trimmed)?;
    public_key
        .verifying_key()
        .verify_strict(payload, &parsed.signature)
        .map_err(|err| CoreError::SignatureVerificationFailed(err.to_string()))
}

pub fn verify_signed_registry_bytes(
    registry_bytes: &[u8],
    signature_text: &str,
    public_key: &TrustedPublicKey,
) -> Result<(), CoreError> {
    verify_detached_signature(registry_bytes, signature_text, public_key)?;
    let parsed: serde_json::Value =
        serde_json::from_slice(registry_bytes).map_err(aether_protocol::ProtocolError::from)?;
    let has_themes = parsed
        .as_object()
        .and_then(|obj| obj.get("themes"))
        .is_some_and(serde_json::Value::is_array);
    if !has_themes {
        return Err(CoreError::UnsafeThemeArchive(
            "registry.json must be a JSON object containing a 'themes' array".to_owned(),
        ));
    }
    Ok(())
}

pub fn sign_file_detached(
    input_path: &Path,
    output_sig_path: &Path,
    seed: &Ed25519SecretSeed,
) -> Result<Ed25519DetachedSignature, CoreError> {
    let payload = fs::read(input_path).map_err(|source| CoreError::Io {
        path: input_path.to_path_buf(),
        source,
    })?;
    let signature = seed.sign_bytes(&payload);
    write_atomic(output_sig_path, signature.to_sig_file_text().as_bytes())?;
    Ok(signature)
}

fn decode_fixed_encoded<const N: usize>(raw: &str) -> Result<[u8; N], String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!(
            "expected {N}-byte hex or base64 value, got empty input"
        ));
    }
    if trimmed.lines().count() != 1 {
        return Err("encoded cryptographic value must be a single line".to_owned());
    }

    if trimmed.len() == N * 2 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        let mut out = [0u8; N];
        for (idx, slot) in out.iter_mut().enumerate() {
            let pair = &trimmed[idx * 2..idx * 2 + 2];
            *slot =
                u8::from_str_radix(pair, 16).map_err(|_| "invalid hexadecimal byte".to_owned())?;
        }
        return Ok(out);
    }

    let decoded = STANDARD
        .decode(trimmed)
        .map_err(|_| format!("invalid {N}-byte hex or base64 encoding"))?;
    if decoded.len() != N {
        return Err(format!(
            "invalid decoded byte length: expected {N}, got {}",
            decoded.len()
        ));
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&decoded);
    Ok(out)
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(char::from(HEX[usize::from(byte >> 4)]));
        out.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    out
}
