//! Finds the files of a glob. A link is followed, but not back into a folder that it's already in.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::{fs, io};

use glob::{MatchOptions, Pattern};

/// An old Windows program writes `ICON.SVG`.
const OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: false,
    require_literal_separator: true,
    require_literal_leading_dot: true,
};

#[derive(Default)]
pub struct Found {
    /// With forward slashes, and beginning as the glob does.
    pub files: BTreeSet<String>,
    /// What's watched beside the folders of the glob: where the links in them lead, and whether that's a whole folder.
    pub linked: BTreeSet<(PathBuf, bool)>,
}

enum Step<'a> {
    Plain(&'a str),
    /// `**`
    Any,
    Like(Pattern),
}

struct Walk<'a> {
    steps: Vec<Step<'a>>,
    found: Found,
    /// Where the links lead that it's in now.
    inside: Vec<PathBuf>,
}

pub fn is_glob(path: &str) -> bool {
    path.contains(['*', '?', '['])
}

/// `pattern` is from `folder`, unless it's absolute.
pub fn find(folder: &Path, pattern: &str) -> Result<Found, String> {
    let steps: Result<Vec<Step>, String> = (pattern.split('/'))
        .map(|step| match step {
            "**" => Ok(Step::Any),
            step if is_glob(step) => Pattern::new(step)
                .map(Step::Like)
                .map_err(|error| format!("{pattern}: {error}")),
            step => Ok(Step::Plain(step)),
        })
        .collect();
    let mut walk = Walk {
        steps: steps?,
        found: Found::default(),
        inside: Vec::new(),
    };
    walk.go(folder, "", 0)?;
    Ok(walk.found)
}

impl Walk<'_> {
    /// `name` is what the glob has come to, and ends in a slash when it's something.
    fn go(&mut self, folder: &Path, name: &str, at: usize) -> Result<(), String> {
        let is_last = at + 1 == self.steps.len();
        let like = match &self.steps[at] {
            Step::Plain(step) => {
                let name = format!("{name}{step}");
                // Joined to a folder, one that begins with a slash or a drive stands by itself.
                let path = folder.join(if step.is_empty() { "/" } else { step });
                if !is_last {
                    return self.go(&path, &format!("{name}/"), at + 1);
                } else if path.is_file() {
                    self.found.files.insert(name);
                }
                return Ok(());
            }
            Step::Any if is_last => return Ok(()),
            Step::Any => {
                self.go(folder, name, at + 1)?;
                None
            }
            Step::Like(pattern) => Some(pattern.clone()),
        };
        for entry in read(folder).map_err(|error| format!("{name}: {error}"))? {
            let Some(file) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let is_meant = match &like {
                Some(pattern) => pattern.matches_with(&file, OPTIONS),
                None => !file.starts_with('.'),
            };
            let path = entry.path();
            let is_folder = path.is_dir();
            if !is_meant || (is_last && is_folder) || (!is_last && !is_folder) {
                continue;
            }
            let is_link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
            let to = is_link.then(|| fs::canonicalize(&path).ok()).flatten();
            let name = format!("{name}{file}");
            if is_last {
                if let Some(parent) = to.as_deref().and_then(Path::parent) {
                    self.found.linked.insert((parent.to_owned(), false));
                }
                if path.is_file() {
                    self.found.files.insert(name);
                }
                continue;
            }
            let after = if like.is_some() { at + 1 } else { at };
            let Some(to) = to else {
                self.go(&path, &format!("{name}/"), after)?;
                continue;
            };
            let here = fs::canonicalize(folder).unwrap_or_default();
            if here.starts_with(&to) || self.inside.iter().any(|folder| folder.starts_with(&to)) {
                continue;
            }
            self.found.linked.insert((to.clone(), true));
            self.inside.push(to);
            self.go(&path, &format!("{name}/"), after)?;
            self.inside.pop();
        }
        Ok(())
    }
}

/// Nothing when it isn't there, as it may have gone since.
fn read(folder: &Path) -> io::Result<Vec<fs::DirEntry>> {
    let folder = if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    };
    match fs::read_dir(folder) {
        Ok(entries) => entries.collect(),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(Vec::new())
        }
        Err(error) => Err(error),
    }
}
