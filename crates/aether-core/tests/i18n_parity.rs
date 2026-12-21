use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::UiLanguage;
use serde_json::{Map, Value};

const REFERENCE_LANG: &str = "es-419";
const EXPECTED_DATE_ARRAYS: [(&str, usize); 4] = [
    ("daysFull", 7),
    ("daysShort", 7),
    ("monthsFull", 12),
    ("monthsShort", 12),
];

fn lang_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shell/bridge/i18n/lang")
}

fn ui_language_codes() -> Vec<&'static str> {
    [
        UiLanguage::EsLatam,
        UiLanguage::EsSpain,
        UiLanguage::Qu,
        UiLanguage::En,
        UiLanguage::De,
        UiLanguage::Pt,
        UiLanguage::Fr,
        UiLanguage::It,
    ]
    .into_iter()
    .map(UiLanguage::as_code)
    .collect()
}

fn load_locale_object(path: &Path) -> Result<Map<String, Value>, String> {
    let raw = fs::read_to_string(path)
        .map_err(|err| format!("{}: failed to read file: {err}", path.display()))?;
    let parsed: Value = serde_json::from_str(&raw)
        .map_err(|err| format!("{}: invalid JSON: {err}", path.display()))?;
    parsed
        .as_object()
        .cloned()
        .ok_or_else(|| format!("{}: root JSON value must be an object", path.display()))
}

fn extract_placeholders(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let bytes = text.as_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes[idx] == b'{'
            && let Some(rel_end) = bytes[idx + 1..].iter().position(|b| *b == b'}')
        {
            let inner = &text[idx + 1..idx + 1 + rel_end];
            if !inner.is_empty()
                && inner
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                found.insert(format!("{{{inner}}}"));
                idx += rel_end + 2;
                continue;
            }
        }
        if bytes[idx] == b'%'
            && idx + 1 < bytes.len()
            && bytes[idx + 1].is_ascii_digit()
            && bytes[idx + 1] != b'0'
        {
            found.insert(format!("%{}", char::from(bytes[idx + 1])));
            idx += 2;
            continue;
        }
        idx += 1;
    }
    found
}

fn flatten_strings(
    prefix: &str,
    map: &Map<String, Value>,
    file_label: &str,
    out: &mut BTreeMap<String, String>,
    errors: &mut Vec<String>,
) {
    for (key, value) in map {
        let full_key = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            Value::String(text) => {
                if text.trim().is_empty() {
                    errors.push(format!(
                        "{file_label}: empty or whitespace value at strings.{full_key}"
                    ));
                }
                out.insert(full_key, text.clone());
            }
            Value::Object(nested) => {
                flatten_strings(&full_key, nested, file_label, out, errors);
            }
            _ => {
                errors.push(format!(
                    "{file_label}: strings.{full_key} must be a string or nested object"
                ));
            }
        }
    }
}

fn validate_date_table(obj: &Map<String, Value>, file_label: &str, errors: &mut Vec<String>) {
    let Some(date_obj) = obj.get("date").and_then(Value::as_object) else {
        errors.push(format!(
            "{file_label}: missing or non-object 'date' section"
        ));
        return;
    };

    for (field, expected_len) in EXPECTED_DATE_ARRAYS {
        let Some(arr) = date_obj.get(field).and_then(Value::as_array) else {
            errors.push(format!("{file_label}: missing or non-array date.{field}"));
            continue;
        };
        if arr.len() != expected_len {
            errors.push(format!(
                "{file_label}: date.{field} length {} != expected {expected_len}",
                arr.len()
            ));
        }
        for (idx, item) in arr.iter().enumerate() {
            match item.as_str() {
                Some(text) if !text.trim().is_empty() => {}
                _ => errors.push(format!(
                    "{file_label}: date.{field}[{idx}] must be a non-empty string"
                )),
            }
        }
    }

    match date_obj.get("prep").and_then(Value::as_str) {
        Some(prep) if !prep.is_empty() => {}
        _ => errors.push(format!(
            "{file_label}: date.prep must be a non-empty string"
        )),
    }
}

fn validate_single_locale_file(
    path: &Path,
    reference_strings: &BTreeMap<String, String>,
    reference_keys: &BTreeSet<&String>,
    errors: &mut Vec<String>,
) {
    let file_label = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("unknown.json")
        .to_owned();
    let stem = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_owned();

    let obj = match load_locale_object(path) {
        Ok(parsed) => parsed,
        Err(err) => {
            errors.push(err);
            return;
        }
    };

    if obj.get("code").and_then(Value::as_str) != Some(stem.as_str()) {
        errors.push(format!(
            "{file_label}: 'code' field must match filename stem '{stem}'"
        ));
    }

    validate_date_table(&obj, &file_label, errors);

    let Some(strings_map) = obj.get("strings").and_then(Value::as_object) else {
        errors.push(format!(
            "{file_label}: missing or non-object 'strings' section"
        ));
        return;
    };

    let mut current_strings = BTreeMap::new();
    flatten_strings("", strings_map, &file_label, &mut current_strings, errors);
    let current_keys: BTreeSet<&String> = current_strings.keys().collect();

    for missing in reference_keys.difference(&current_keys) {
        errors.push(format!("{file_label}: missing key strings.{missing}"));
    }
    for extra in current_keys.difference(reference_keys) {
        errors.push(format!("{file_label}: extra key strings.{extra}"));
    }
    for (key, ref_val) in reference_strings {
        if let Some(cur_val) = current_strings.get(key) {
            let ref_ph = extract_placeholders(ref_val);
            let cur_ph = extract_placeholders(cur_val);
            if ref_ph != cur_ph {
                errors.push(format!(
                    "{file_label}: placeholder mismatch at strings.{key}: expected {ref_ph:?}, found {cur_ph:?}"
                ));
            }
        }
    }
}

#[test]
fn i18n_language_files_have_full_parity_and_valid_placeholders() -> Result<(), String> {
    let dir = lang_dir();
    if !dir.is_dir() {
        return Err(format!("i18n lang directory missing: {}", dir.display()));
    }

    let mut errors = Vec::new();
    for code in ui_language_codes() {
        let expected_path = dir.join(format!("{code}.json"));
        if !expected_path.is_file() {
            errors.push(format!(
                "missing locale file for UiLanguage::{code}: {}",
                expected_path.display()
            ));
        }
    }

    let mut json_files: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|err| format!("failed to read {}: {err}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some("json")
        })
        .collect();
    json_files.sort();

    let reference_path = dir.join(format!("{REFERENCE_LANG}.json"));
    let reference_obj = load_locale_object(&reference_path)?;
    let reference_strings_map = reference_obj
        .get("strings")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{REFERENCE_LANG}.json: missing or non-object 'strings' section"))?;
    let mut reference_strings = BTreeMap::new();
    flatten_strings(
        "",
        reference_strings_map,
        &format!("{REFERENCE_LANG}.json"),
        &mut reference_strings,
        &mut errors,
    );
    validate_date_table(
        &reference_obj,
        &format!("{REFERENCE_LANG}.json"),
        &mut errors,
    );

    let reference_keys: BTreeSet<&String> = reference_strings.keys().collect();
    for path in &json_files {
        validate_single_locale_file(path, &reference_strings, &reference_keys, &mut errors);
    }

    if !errors.is_empty() {
        return Err(format!("i18n parity check failed:\n{}", errors.join("\n")));
    }

    Ok(())
}
