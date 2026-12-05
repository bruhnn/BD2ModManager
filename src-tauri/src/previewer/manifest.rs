use std::{collections::BTreeMap, path::{Component, Path}};

use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::Deserialize;

const PREVIEW_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDRGMDYzREVBMEE3OTUyNTEKUldSUlVua0s2ajBHVHlFOHVsRkZOa1F0eXpCMUZVc3l6M2FUT3F1Ujl6R2JPQ2lXTVpGWEpybTYK";

#[derive(Deserialize, Debug, Clone)]
pub struct PreviewManifest {
    pub version: String,
    pub channel: String,
    pub min_manager_version: String,
    pub zip_sha256: String,
    pub files: BTreeMap<String, String>,
}

fn base64_to_string(value: &str) -> Result<String, String> {
    let bytes = STANDARD.decode(value.trim()).map_err(|e| format!("invalid base64: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("invalid text: {e}"))
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_safe_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && Path::new(path).components().all(|part| matches!(part, Component::Normal(_)))
}

pub fn verify_manifest(manifest: &str, signature: &str) -> Result<PreviewManifest, String> {
    let public_key = PublicKey::decode(&base64_to_string(PREVIEW_PUBLIC_KEY)?).map_err(|e| e.to_string())?;
    let signature = Signature::decode(&base64_to_string(signature)?).map_err(|e| e.to_string())?;
    public_key
        .verify(manifest.as_bytes(), &signature, true)
        .map_err(|e| format!("manifest signature is not valid: {e}"))?;

    let manifest: PreviewManifest = serde_json::from_str(manifest).map_err(|e| format!("invalid manifest: {e}"))?;

    Version::parse(&manifest.version).map_err(|e| format!("invalid manifest version: {e}"))?;
    Version::parse(&manifest.min_manager_version).map_err(|e| format!("invalid min_manager_version: {e}"))?;
    if !is_sha256(&manifest.zip_sha256) {
        return Err("invalid zip_sha256".into());
    }
    if !manifest.files.contains_key("index.html") {
        return Err("manifest has no index.html".into());
    }
    if let Some((path, _)) = manifest.files.iter().find(|(path, hash)| !is_safe_path(path) || !is_sha256(hash)) {
        return Err(format!("invalid manifest entry: {path}"));
    }

    Ok(manifest)
}
