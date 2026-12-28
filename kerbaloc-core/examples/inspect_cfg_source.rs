//! Emit the source parse tree for comparison with an external ConfigNode oracle.
use kerbaloc_core::cfg;
use std::path::Path;

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().collect();
    anyhow::ensure!(arguments.len() == 2, "Usage: inspect_cfg_source INPUT.cfg");
    let text = std::fs::read_to_string(Path::new(&arguments[1]))?;
    let parsed = cfg::parse_source(&text);
    println!(
        "{}",
        serde_json::json!({"root": parsed.root, "warnings": parsed.warnings})
    );
    Ok(())
}
