//! Says for roblox-ts what's in a Luau module.

use crate::Drawing;
use crate::luau::{add, is_word, notice, quoted};

/// The types of a Luau module with these drawings, which go in a .d.ts beside it.
pub fn types(from: &str, drawings: &[(String, Drawing)]) -> String {
    let mut text = format!(
        "// {}\nimport type {{ Drawing }} from \"@rbxts/luau-svg\";\n\ndeclare const drawings: {{\n",
        notice(from)
    );
    for (name, drawing) in drawings {
        let ids: Vec<String> = drawing.ids().into_iter().map(quoted).collect();
        let ids = if ids.is_empty() {
            "never".to_owned()
        } else {
            ids.join(" | ")
        };
        let name = if is_word(name) {
            name.clone()
        } else {
            quoted(name)
        };
        add(&mut text, 1, &format!("readonly {name}: Drawing<{ids}>;"));
    }
    text += "};\nexport = drawings;\n";
    text
}
