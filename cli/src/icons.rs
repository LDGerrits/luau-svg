//! Fetches icons from the sets that Iconify has, and says in each file whose it is.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::ErrorKind;
use std::panic::resume_unwind;
use std::path::Path;
use std::process::Command;
use std::thread;

use serde::Deserialize;

use crate::project::STACK;
use crate::{Error, Options, compile};

pub const API: &str = "https://api.iconify.design";
const SETS: &str = "https://icon-sets.iconify.design";
/// As many as are suggested for a name that isn't there.
const MOST_NEAR: usize = 3;

/// They ask for no more than that their text stays with the files.
const FREE: &[&str] = &[
    "0BSD",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "CC0-1.0",
    "ISC",
    "MIT",
    "MIT-0",
    "OFL-1.1",
    "Unlicense",
];
const NAMES_THE_MAKER: &[&str] = &["CC-BY-3.0", "CC-BY-4.0"];
const PATIENCE_SECONDS: &str = "30";

#[derive(Default)]
pub struct Added {
    /// From the root, each with whose it is.
    pub files: Vec<(String, String)>,
    pub mistakes: Vec<String>,
    /// What a licence asks for.
    pub duties: Vec<String>,
}

#[derive(Deserialize)]
struct Set {
    name: String,
    author: Author,
    license: License,
}

#[derive(Deserialize)]
struct Author {
    name: String,
}

#[derive(Deserialize)]
struct License {
    title: String,
    #[serde(default)]
    spdx: String,
    #[serde(default)]
    url: String,
}

/// Puts each icon, such as `lucide:heart`, in the folder as a file of its own. `folder` is from `root`, which is where
/// the project is.
pub fn add(api: &str, icons: &[String], root: &Path, folder: &str) -> Added {
    let mut added = Added::default();
    let mut sets: HashMap<&str, Set> = HashMap::new();
    let mut duties: BTreeMap<&str, String> = BTreeMap::new();
    for icon in icons {
        let Some((prefix, name)) = icon
            .split_once(':')
            .filter(|(prefix, name)| [prefix, name].iter().all(|part| is_plain(part)))
        else {
            added.mistakes.push(format!(
                "{icon}: an icon is called by its set and its name, such as lucide:heart. Look for one on {SETS}"
            ));
            continue;
        };
        if !sets.contains_key(prefix) {
            match set(api, prefix) {
                Ok(set) => {
                    sets.insert(prefix, set);
                }
                Err(problem) => {
                    added.mistakes.push(format!("{icon}: {problem}"));
                    continue;
                }
            }
        }
        let set = &sets[prefix];
        match put(api, (prefix, name), set, root, folder) {
            Ok(file) => {
                added.files.push((file, set.credit()));
                if let Some(duty) = set.duty() {
                    duties.insert(prefix, duty);
                }
            }
            Err(problem) => added.mistakes.push(format!("{icon}: {problem}")),
        }
    }
    added.duties = duties.into_values().collect();
    added
}

/// Nothing else can be in an address or the name of a file.
fn is_plain(part: &str) -> bool {
    let is_known =
        |letter: u8| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-';
    !part.is_empty() && part.bytes().all(is_known)
}

fn set(api: &str, prefix: &str) -> Result<Set, String> {
    let address = format!("{api}/collections?prefixes={prefix}");
    let mut sets: HashMap<String, Set> = match fetch(&address)? {
        Some(text) => serde_json::from_str(&text).map_err(|error| format!("{address}: {error}"))?,
        None => HashMap::new(),
    };
    sets.remove(prefix)
        .ok_or_else(|| format!("there's no set called {prefix}. All of them are on {SETS}"))
}

/// All names of a set, by their kinds when it has those.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Names {
    uncategorized: Vec<String>,
    categories: HashMap<String, Vec<String>>,
    aliases: HashMap<String, String>,
}

fn unknown(api: &str, (prefix, name): (&str, &str), set: &Set) -> String {
    let names: Names = fetch(&format!("{api}/collection?prefix={prefix}"))
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let all = (names.uncategorized.iter())
        .chain(names.categories.values().flatten())
        .chain(names.aliases.keys());
    let mut near: Vec<(Distance, &String)> = all
        .filter_map(|other| Some((distance(name, other)?, other)))
        .collect();
    near.sort();
    near.dedup();
    let near: Vec<String> = (near.iter().take(MOST_NEAR))
        .map(|(_, other)| format!("{prefix}:{other}"))
        .collect();
    let hint = if near.is_empty() {
        String::new()
    } else {
        format!(" Did you mean {}?", near.join(", "))
    };
    format!(
        "{} has no icon called {name}.{hint} All of them are on {SETS}/{prefix}",
        set.name
    )
}

/// Whether it lacks a word, and how many letters are another.
type Distance = (bool, usize);

/// When that's near enough to be meant.
fn distance(name: &str, other: &str) -> Option<Distance> {
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (i, a) in name.bytes().enumerate() {
        let mut before = i;
        row[0] = i + 1;
        for (j, b) in other.bytes().enumerate() {
            let change = before + usize::from(a != b);
            before = row[j + 1];
            row[j + 1] = change.min(before + 1).min(row[j] + 1);
        }
    }
    let letters = row[other.len()];
    let has_words = name
        .split('-')
        .all(|word| other.split('-').any(|part| part == word));
    (letters <= 1 + name.len() / 5 || has_words).then_some((!has_words, letters))
}

/// Gives the file it went in. That has the name of the set before it when another icon has its name already.
fn put(
    api: &str,
    (prefix, name): (&str, &str),
    set: &Set,
    root: &Path,
    folder: &str,
) -> Result<String, String> {
    let svg = fetch(&format!("{api}/{prefix}/{name}.svg"))?
        .ok_or_else(|| unknown(api, (prefix, name), set))?;
    let text = format!("<!-- {} -->\n{}\n", set.notice(prefix, name), svg.trim());
    let compiled = thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, || compile(&text, &Options::default()))
            .expect("a thread to compile on")
            .join()
            .unwrap_or_else(|panic| resume_unwind(panic))
    });
    compiled.map_err(|Error { problems }| {
        let all: Vec<String> = problems.into_iter().map(|problem| problem.what).collect();
        format!("it can't be drawn: {}", all.join(", "))
    })?;
    let start = format!("<!-- {}", called(prefix, name));
    for name in [name.to_owned(), format!("{prefix}-{name}")] {
        let file = if folder.is_empty() {
            format!("{name}.svg")
        } else {
            format!("{folder}/{name}.svg")
        };
        let path = root.join(&file);
        match fs::read_to_string(&path) {
            Ok(there) if there.replace("\r\n", "\n") == text => return Ok(file),
            Ok(there) if there.starts_with(&start) => {
                return Err(format!(
                    "{file} is this icon, but it has changed since. Delete it to have it anew"
                ));
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return fs::create_dir_all(root.join(folder))
                    .and_then(|()| fs::write(path, text))
                    .map(|()| file)
                    .map_err(|error| error.to_string());
            }
            _ => {}
        }
    }
    Err(format!(
        "there's another {name}.svg and {prefix}-{name}.svg already. Delete one or give it another name first"
    ))
}

/// How its file begins. Two dashes can't be in a comment, and in an address this is the same.
fn called(prefix: &str, name: &str) -> String {
    format!("{prefix}:{name}, from ").replace("--", "-%2D")
}

/// Nothing when it isn't there. It has curl do it, which every system has, and which knows of its proxy and certificates.
fn fetch(address: &str) -> Result<Option<String>, String> {
    let answer = Command::new("curl")
        .args(["--silent", "--show-error", "--location"])
        .args(["--max-time", PATIENCE_SECONDS])
        .args(["--write-out", "%{http_code}", address])
        .output()
        .map_err(|error| format!("it needs curl to fetch icons: {error}"))?;
    if !answer.status.success() {
        let problem = String::from_utf8_lossy(&answer.stderr);
        return Err(format!("{address}: {}", problem.trim()));
    }
    let text = String::from_utf8_lossy(&answer.stdout);
    let (text, status) = text.split_at(text.len().saturating_sub(3));
    match status {
        "200" => Ok(Some(text.to_owned())),
        "404" => Ok(None),
        _ => Err(format!("{address}: it answered with {status}")),
    }
}

impl Set {
    fn credit(&self) -> String {
        format!(
            "{} by {}, {}",
            self.name, self.author.name, self.license.title
        )
    }

    fn notice(&self, prefix: &str, name: &str) -> String {
        let credit = format!("{}. {}", self.credit(), self.license.url);
        called(prefix, name) + &credit.trim().replace("--", "-%2D")
    }

    /// What its licence asks for, when that's more than most do.
    fn duty(&self) -> Option<String> {
        let License { title, spdx, url } = &self.license;
        if FREE.contains(&spdx.as_str()) {
            None
        } else if NAMES_THE_MAKER.contains(&spdx.as_str()) {
            Some(format!(
                "{}: with {title}, your game has to say that they're by {}. {url}",
                self.name, self.author.name
            ))
        } else {
            Some(format!(
                "{}: read its licence before you use it, {title}. {url}",
                self.name
            ))
        }
    }
}
