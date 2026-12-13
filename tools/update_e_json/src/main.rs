//! Updates `schema/e-json-schema.json` and the generated `src/e_json_generated_types.rs` in the griphos crate.
//!
//! Usage: `cargo run -p update-e-json [-- <schema.json>]`
//!
//! By default, the schema is fetched from the URL in `[package.metadata.e_json_schema]` in the top level `Cargo.toml`.
//! If a path is given, the schema is read from that file instead.

use std::fs;
use std::path::Path;
use std::process::Command;

use schemars::schema::RootSchema;
use typify::{TypeSpace, TypeSpaceSettings};

fn main() {
    let root_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let schema_path = root_dir.join("schema/e-json-schema.json");
    let generated_path = root_dir.join("src/e_json_generated_types.rs");

    let schema = match std::env::args().nth(1) {
        Some(path) => fs::read_to_string(&path).unwrap_or_else(|e| panic!("Failed to read {path}: {e}")),
        None => {
            let cargo_toml = fs::read_to_string(root_dir.join("Cargo.toml")).expect("Failed to read Cargo.toml");
            let cargo: toml::Value = toml::from_str(&cargo_toml).expect("Failed to parse Cargo.toml");
            let url = cargo["package"]["metadata"]["e_json_schema"]["url"]
                .as_str()
                .expect("Missing schema URL in Cargo.toml");
            println!("Fetching {url}");
            ureq::get(url)
                .call()
                .expect("Failed to fetch schema")
                .body_mut()
                .read_to_string()
                .expect("Failed to read schema")
        }
    };

    let root: RootSchema = serde_json::from_str(&schema).expect("Failed to parse schema");

    // `component` discriminates the seven component kinds (Node, Infeeder, Gen, Load, Line, Connector, Transformer) via
    // if/then, which typify can't process - it's excluded here and hand-written instead as a `#[serde(tag = "type")]`
    // enum (see src/e_json.rs).
    let defs: Vec<_> = root.definitions.into_iter().filter(|(name, _)| name != "component").collect();

    let mut type_space = TypeSpace::new(&TypeSpaceSettings::default());
    type_space.add_ref_types(defs).expect("Failed to process schema definitions");
    let code = format!(
        "// Generated from schema/e-json-schema.json by `cargo run -p update-e-json`. Do not edit by hand.\n\n{}\n",
        type_space.to_stream()
    );

    fs::write(&schema_path, &schema).expect("Failed to write schema/e-json-schema.json");
    fs::write(&generated_path, code).expect("Failed to write src/e_json_generated_types.rs");

    let status = Command::new("rustfmt")
        .args(["--edition", "2024"])
        .arg(&generated_path)
        .status()
        .expect("Failed to run rustfmt");
    assert!(status.success(), "rustfmt failed on src/e_json_generated_types.rs");

    println!("Updated schema/e-json-schema.json and src/e_json_generated_types.rs");
}
