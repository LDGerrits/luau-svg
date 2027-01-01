//! Writes the first `luau-svg.toml` of a project.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::project::{CONFIG, slashed};

const ICONS: &str = "assets/icons";
/// Further down it's hardly the icons of the game.
const DEEPEST: usize = 6;
/// Folders of other people's files.
const OTHERS: &[&str] = &[
    "node_modules",
    "Packages",
    "DevPackages",
    "ServerPackages",
    "target",
];

const NOT_IN_A_GLOB: &[char] = &['*', '?', '[', '"', '\\'];

pub struct Started {
    pub is_roblox_ts: bool,
    pub icons: String,
    /// Whether there are icons in that folder already.
    pub has_some: bool,
}

/// It's for roblox-ts when the project is, and takes the icons that are there when they're all in one folder.
pub fn start(folder: &Path) -> Result<Started, String> {
    let config = folder.join(CONFIG);
    if config.exists() {
        return Err(format!("there's a {CONFIG} already"));
    }
    let is_roblox_ts = fs::read_to_string(folder.join("package.json"))
        .is_ok_and(|text| text.contains("\"roblox-ts\"") || text.contains("\"@rbxts/"));
    let mut folders = BTreeSet::new();
    look(folder, DEEPEST, &mut folders);
    let only = (folders.first())
        .filter(|_| folders.len() == 1)
        .and_then(|found| found.strip_prefix(folder).ok())
        .map(slashed)
        .filter(|found| !found.contains(NOT_IN_A_GLOB));
    let has_some = only.is_some();
    let icons = only.unwrap_or_else(|| ICONS.to_owned());
    let input = if icons.is_empty() {
        "*.svg".to_owned()
    } else {
        format!("{icons}/*.svg")
    };
    let language = if is_roblox_ts { "roblox-ts" } else { "luau" };
    let text = format!(
        "language = \"{language}\"\n\n\
         # Each .svg of the input is a drawing in the output.\n\
         [[drawings]]\n\
         input = \"{input}\"\n\
         output = \"src/shared/icons.luau\"\n"
    );
    fs::create_dir_all(folder.join(&icons))
        .and_then(|()| fs::write(config, text))
        .map_err(|error| format!("{CONFIG}: {error}"))?;
    Ok(Started {
        is_roblox_ts,
        icons,
        has_some,
    })
}

/// The folders that have an .svg in them.
fn look(folder: &Path, deep: usize, found: &mut BTreeSet<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        let name = name.to_string_lossy();
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_folder && deep > 0 && !name.starts_with('.') && !OTHERS.contains(&&*name) {
            look(&path, deep - 1, found);
        } else if !is_folder && path.extension() == Some(OsStr::new("svg")) {
            found.insert(folder.to_owned());
        }
    }
}
