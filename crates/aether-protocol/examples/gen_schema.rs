//! Prints the JSON Schema for `manifest.json` v2 (`themes/manifest.schema.json`).

use aether_protocol::ThemeManifest;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = ThemeManifest::json_schema();
    let json = serde_json::to_string_pretty(&schema)?;
    println!("{json}");
    Ok(())
}
