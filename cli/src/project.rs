//! What a `luau-svg.toml` lists, and the modules that come of it.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;
use std::{fs, io, thread};

use serde::Deserialize;

use crate::files::{self, is_glob};
use crate::{Drawing, Error, Fonts, Names, Options, compile, luau, roblox_ts};

pub const CONFIG: &str = "luau-svg.toml";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub names: Names,
    /// Globs of the fonts that text may use.
    #[serde(default)]
    pub fonts: Vec<String>,
    pub drawings: Vec<Source>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Luau,
    #[serde(rename = "roblox-ts")]
    RobloxTs,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// A glob of .svg files.
    pub input: String,
    /// The module they go in. `{dir}` in it is the folder of each file, so that one glob can fill several modules.
    pub output: String,
    /// A colour that becomes `currentColor`.
    #[serde(default)]
    pub current_color: Option<Rgb>,
}

/// A colour as CSS has it, such as `#000` or `black`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(try_from = "String")]
pub struct Rgb(pub [u8; 3]);

impl TryFrom<String> for Rgb {
    type Error = String;

    fn try_from(text: String) -> Result<Rgb, String> {
        svgtypes::Color::from_str(&text)
            .ok()
            .filter(|color| color.alpha == 255)
            .map(|color| Rgb([color.red, color.green, color.blue]))
            .ok_or_else(|| format!("{text} is no colour. Write one such as \"#000\""))
    }
}

pub struct Project {
    /// Everything in the config goes from here.
    pub folder: PathBuf,
    pub config: Config,
}

/// What came of a project. A module with a mistake in one of its drawings isn't there.
pub struct Built {
    pub modules: Vec<Module>,
    pub mistakes: Vec<String>,
    /// The modules from before that have no drawings any more.
    pub leftovers: Vec<String>,
    /// What may be meant otherwise, and is no mistake.
    pub hints: Vec<String>,
}

pub struct Module {
    /// With forward slashes, from the folder of the project.
    pub path: String,
    pub text: String,
    /// The same, for roblox-ts.
    pub types: Option<(String, String)>,
    pub count: usize,
}

/// The files of one module.
#[derive(Default)]
struct Group {
    /// Each with the colour in it that becomes `currentColor`.
    files: BTreeMap<String, Option<Rgb>>,
    from: BTreeSet<String>,
}

/// The `luau-svg.toml` in this folder, or in the nearest one above it that has one.
pub fn find_config(folder: &Path) -> Option<PathBuf> {
    folder
        .ancestors()
        .map(|folder| folder.join(CONFIG))
        .find(|file| file.is_file())
}

impl Project {
    /// Or what's wrong with it.
    pub fn load(config: &Path) -> Result<Project, String> {
        let name = slashed(config);
        let text = fs::read_to_string(config).map_err(|error| format!("{name}: {error}"))?;
        let parsed = toml::from_str(&text).map_err(|error| {
            let hint = if text.contains("\n[drawings]") || text.starts_with("[drawings]") {
                "\nThere can be several, so write [[drawings]]"
            } else {
                ""
            };
            format!("{name}: {}{hint}", error.to_string().trim_end())
        })?;
        Ok(Project {
            folder: config.parent().unwrap_or(Path::new("")).to_owned(),
            config: parsed,
        })
    }

    /// Makes every module, and writes none. What's wrong with the config itself is an error.
    pub fn build(&self) -> Result<Built, String> {
        let options = Options {
            fonts: self.fonts()?,
        };
        let groups = self.groups()?;
        let files: Vec<&String> = (groups.values())
            .flat_map(|group| group.files.keys())
            .collect();
        let mut compiled = self.compile_all(&files, &options).into_iter();

        let mut built = Built {
            modules: Vec::new(),
            mistakes: Vec::new(),
            leftovers: self.leftovers(&groups),
            hints: Vec::new(),
        };
        // Whether any drawing has the colour.
        let mut currents: BTreeMap<[u8; 3], bool> = BTreeMap::new();
        for (output, group) in &groups {
            let before = built.mistakes.len();
            let mut drawings: BTreeMap<String, Drawing> = BTreeMap::new();
            let mut names: BTreeMap<String, &String> = BTreeMap::new();
            for ((file, current), drawing) in group.files.iter().zip(compiled.by_ref()) {
                let name = self.name_of(file);
                match names.entry(name.clone()) {
                    Entry::Occupied(other) => {
                        let is_called_alike =
                            Path::new(other.get()).file_stem() == Path::new(file).file_stem();
                        built.mistakes.push(format!(
                            "{file}: it would be called {name}, as {} is in the same module. Rename one of them{}",
                            other.get(),
                            if is_called_alike { "" } else { ", or set names to \"file\"" },
                        ));
                    }
                    Entry::Vacant(free) => {
                        free.insert(file);
                    }
                }
                match drawing {
                    Ok(mut drawing) => {
                        if let Some(Rgb(color)) = current {
                            let before = drawing.clone();
                            drawing.make_current(*color);
                            *currents.entry(*color).or_default() |= drawing != before;
                        }
                        drawings.insert(name, drawing);
                    }
                    Err(mistakes) => built.mistakes.extend(mistakes),
                }
            }
            if built.mistakes.len() == before {
                built
                    .modules
                    .push(self.module(output, drawings, &origin(&group.from)));
            }
        }
        for ([red, green, blue], _) in currents.iter().filter(|(_, is_used)| !**is_used) {
            built.hints.push(format!(
                "current_color: no drawing has the colour #{red:02x}{green:02x}{blue:02x}, so it changes nothing"
            ));
        }
        Ok(built)
    }

    /// What the drawing of a file is called in its module.
    pub fn name_of(&self, file: &str) -> String {
        let stem = Path::new(file).file_stem().and_then(OsStr::to_str);
        self.config.names.of(stem.unwrap_or(file))
    }

    /// The folder that its drawings are in, if that's one and the same for all of them.
    pub fn home(&self) -> Option<String> {
        let folders: BTreeSet<String> = (self.config.drawings.iter())
            .map(|source| halves(&given(&source.input)).0.to_owned())
            .collect();
        folders
            .first()
            .filter(|folder| folders.len() == 1 && !is_glob(folder))
            .cloned()
    }

    /// An absolute path to something in the project, as it's from the folder of the project.
    pub fn within(&self, path: &str) -> String {
        let home = fs::canonicalize(if self.folder.as_os_str().is_empty() {
            Path::new(".")
        } else {
            &self.folder
        });
        // It may not be there yet, unlike the folder that the project is in.
        let inside = home.ok().and_then(|home| {
            let path = Path::new(path);
            let real = path.ancestors().find_map(|above| {
                let rest = path.strip_prefix(above).ok()?;
                Some(fs::canonicalize(above).ok()?.join(rest))
            })?;
            (path.is_absolute()).then(|| real.strip_prefix(&home).map(slashed).ok())?
        });
        inside.unwrap_or_else(|| path.to_owned())
    }

    /// Whether one of its modules gets this file.
    pub fn has(&self, file: &str) -> bool {
        let inputs = self.config.drawings.iter().map(|source| &source.input);
        inputs
            .flat_map(|input| self.matches(input).unwrap_or_default())
            .any(|found| found == tidy(file))
    }

    /// The folders that all of its files are in, and whether those in them count as well.
    pub(crate) fn places(&self) -> Vec<(PathBuf, bool)> {
        let inputs = self.config.drawings.iter().map(|source| &source.input);
        let patterns: Vec<&String> = inputs.chain(&self.config.fonts).collect();
        let linked = (patterns.iter())
            .filter_map(|pattern| files::find(&self.folder, &given(pattern)).ok())
            .flat_map(|found| found.linked);
        (patterns.iter())
            .map(|pattern| {
                let pattern = given(pattern);
                let (folder, _) = halves(&pattern);
                let is_plain = |step: &&str| !is_glob(step);
                let plain: Vec<&str> = folder.split('/').take_while(is_plain).collect();
                let place = self.folder.join(plain.join("/"));
                (place, is_glob(folder))
            })
            .chain(linked)
            .collect()
    }

    fn module(&self, output: &str, drawings: BTreeMap<String, Drawing>, from: &str) -> Module {
        let drawings: Vec<(String, Drawing)> = drawings.into_iter().collect();
        Module {
            path: output.to_owned(),
            text: luau::module(from, &drawings),
            types: (self.config.language == Language::RobloxTs)
                .then(|| (types_path(output), roblox_ts::types(from, &drawings))),
            count: drawings.len(),
        }
    }

    /// Each in turn, or what's wrong with it.
    fn compile_all(
        &self,
        files: &[&String],
        options: &Options,
    ) -> Vec<Result<Drawing, Vec<String>>> {
        let threads = thread::available_parallelism().map_or(1, usize::from);
        let some = files.len().div_ceil(threads).max(FEWEST_A_THREAD);
        let compile_some = |files: &[&String]| -> Vec<_> {
            (files.iter())
                .map(|file| self.compile_one(file, options))
                .collect()
        };
        thread::scope(|scope| {
            let parts: Vec<_> = (files.chunks(some))
                .map(|files| {
                    thread::Builder::new()
                        .stack_size(STACK)
                        .spawn_scoped(scope, move || compile_some(files))
                        .expect("a thread to compile on")
                })
                .collect();
            (parts.into_iter())
                .flat_map(|part| part.join().unwrap_or_else(|panic| resume_unwind(panic)))
                .collect()
        })
    }

    fn compile_one(&self, file: &str, options: &Options) -> Result<Drawing, Vec<String>> {
        let text =
            fs::read(self.folder.join(file)).map_err(|error| vec![format!("{file}: {error}")])?;
        let text = String::from_utf8(text).map_err(|_| {
            vec![format!(
                "{file}: it isn't in UTF-8. Save it again in that encoding"
            )]
        })?;
        compile(&text, options).map_err(|Error { problems }| {
            problems
                .into_iter()
                .map(|problem| match problem.line {
                    Some(line) => format!("{file}:{line}: {}", problem.what),
                    None => format!("{file}: {}", problem.what),
                })
                .collect()
        })
    }

    fn fonts(&self) -> Result<Fonts, String> {
        let mut files = Vec::new();
        for pattern in &self.config.fonts {
            files.extend(self.find(pattern)?);
        }
        let data: Result<Vec<Vec<u8>>, String> = files
            .iter()
            .map(|file| {
                fs::read(self.folder.join(file)).map_err(|error| format!("{file}: {error}"))
            })
            .collect();
        Fonts::new(data?).map_err(|index| {
            format!(
                "{}: it's no .ttf, .otf or .ttc, or has no name in it",
                files[index]
            )
        })
    }

    fn groups(&self) -> Result<BTreeMap<String, Group>, String> {
        let mut groups: BTreeMap<String, Group> = BTreeMap::new();
        for source in &self.config.drawings {
            let (input, output) = (given(&source.input), given(&source.output));
            if !(output.ends_with(".luau") || output.ends_with(".lua")) {
                return Err(format!("{output}: an output has to end in .luau"));
            }
            if output.replace(DIR, "").contains(['{', '}']) {
                return Err(format!("{output}: only {DIR} can be in an output"));
            }
            let (_, last) = halves(&input);
            let files = self.find(&input).map_err(|problem| {
                let hint = if problem.contains(": there are no such files") {
                    ". Put an .svg there, or fetch one: luau-svg add lucide:heart"
                } else {
                    ""
                };
                problem + hint
            })?;
            for file in files {
                let (folder, _) = halves(&file);
                let module =
                    tidy(&output.replace(DIR, if folder.is_empty() { "." } else { folder }));
                let group = groups.entry(module).or_default();
                group
                    .from
                    .insert(if output.contains(DIR) && !folder.is_empty() {
                        format!("{folder}/{last}")
                    } else {
                        input.clone()
                    });
                group.files.insert(file, source.current_color);
            }
        }
        Ok(groups)
    }

    /// With a module for each folder, one stays behind when the last drawing goes from its folder. So do types, when the
    /// language is Luau after all.
    fn leftovers(&self, groups: &BTreeMap<String, Group>) -> Vec<String> {
        let mut leftovers = BTreeSet::new();
        if self.config.language == Language::Luau {
            leftovers.extend(groups.keys().map(|module| types_path(module)));
        }
        for Source { input, output, .. } in &self.config.drawings {
            let (input, output) = (given(input), given(output));
            if !output.contains(DIR) {
                continue;
            }
            let (folder, _) = halves(&input);
            let folder = if folder.is_empty() { "." } else { folder };
            let pattern = tidy(&output.replace(DIR, folder));
            // `**` only stands for whole folders: `out/**.luau` is `out/**/*.luau`.
            let steps: Vec<String> = (pattern.split('/'))
                .map(|step| match step.strip_prefix("**") {
                    Some(rest) if !rest.is_empty() => format!("**/*{rest}"),
                    _ => step.to_owned(),
                })
                .collect();
            // What can't be looked for that way is only not told of.
            let modules = steps.join("/");
            for pattern in [types_path(&modules), modules] {
                leftovers.extend(self.matches(&pattern).unwrap_or_default());
            }
        }
        let types: BTreeSet<String> = match self.config.language {
            Language::Luau => BTreeSet::new(),
            Language::RobloxTs => groups.keys().map(|module| types_path(module)).collect(),
        };
        leftovers.retain(|file| {
            !groups.contains_key(file)
                && !types.contains(file)
                && fs::read_to_string(self.folder.join(file)).is_ok_and(|text| luau::is_ours(&text))
        });
        leftovers.into_iter().collect()
    }

    /// The files of a glob, with forward slashes, from the folder of the project.
    fn find(&self, pattern: &str) -> Result<Vec<String>, String> {
        let files = self.matches(pattern)?;
        if files.is_empty() && self.folder.join(given(pattern)).is_dir() {
            let folder = given(pattern);
            let folder = folder.trim_end_matches('/');
            return Err(format!("{folder} is a folder: write {folder}/*.svg"));
        } else if files.is_empty() {
            return Err(format!("{}: there are no such files", given(pattern)));
        }
        Ok(files)
    }

    fn matches(&self, pattern: &str) -> Result<Vec<String>, String> {
        let pattern = given(pattern);
        // Its name may have a letter that means something in a glob.
        if self.folder.join(&pattern).is_file() {
            return Ok(vec![tidy(&pattern)]);
        }
        let found = files::find(&self.folder, &pattern)?;
        Ok(found.files.iter().map(|file| tidy(file)).collect())
    }
}

const DIR: &str = "{dir}";
/// Fewer are done before another thread has begun.
const FEWEST_A_THREAD: usize = 16;
/// Groups can be a thousand deep, and a thread of its own has too little for that.
pub(crate) const STACK: usize = 32 << 20;

impl Module {
    /// The files that it's made of, by path.
    pub fn files(&self) -> impl Iterator<Item = (&str, &str)> {
        let types = self
            .types
            .as_ref()
            .map(|(path, text)| (path.as_str(), text.as_str()));
        [(self.path.as_str(), self.text.as_str())]
            .into_iter()
            .chain(types)
    }

    /// The first of its files that isn't as it should be.
    pub fn stale(&self, folder: &Path) -> Option<&str> {
        self.files()
            .find(|(path, text)| !is_written(&folder.join(path), text))
            .map(|(path, _)| path)
    }

    /// Whether anything had to be written.
    pub fn write(&self, folder: &Path) -> Result<bool, String> {
        for (path, _) in self.files() {
            let is_other = fs::read(folder.join(path)).is_ok_and(|there| {
                let there = String::from_utf8_lossy(&there);
                !there.trim().is_empty() && !luau::is_ours(&there)
            });
            if is_other {
                return Err(format!(
                    "{path}: luau-svg didn't write this file, so it leaves it as it is. Delete it, or choose another output"
                ));
            }
        }
        let mut has_changed = false;
        for (path, text) in self.files() {
            let file = folder.join(path);
            if !is_written(&file, text) {
                replace(&file, text).map_err(|error| format!("{path}: {error}"))?;
                has_changed = true;
            }
        }
        Ok(has_changed)
    }
}

/// Git may have given the lines other ends.
fn is_written(file: &Path, text: &str) -> bool {
    fs::read_to_string(file).is_ok_and(|there| there.replace("\r\n", "\n") == text)
}

/// All at once, so that nothing that watches the file reads half of it.
fn replace(file: &Path, text: &str) -> io::Result<()> {
    // Behind a link, it's the file it leads to that changes.
    let file = fs::canonicalize(file).unwrap_or_else(|_| file.to_owned());
    let folder = file.parent().unwrap_or(Path::new(""));
    if !folder.as_os_str().is_empty() {
        fs::create_dir_all(folder)?;
    }
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let beside = folder.join(format!(".{name}.{}.tmp", std::process::id()));
    fs::write(&beside, text)
        .and_then(|()| rename(&beside, &file))
        .inspect_err(|_| {
            let _ = fs::remove_file(&beside);
        })
}

/// On Windows that fails for as long as another program reads the file.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = if cfg!(windows) { 10 } else { 0 };
    loop {
        match fs::rename(from, to) {
            Err(error) if tries > 0 && error.kind() == io::ErrorKind::PermissionDenied => {
                tries -= 1;
                thread::sleep(Duration::from_millis(20));
            }
            done => return done,
        }
    }
}

/// roblox-ts looks for `index.d.ts` beside an `init.luau`.
fn types_path(module: &str) -> String {
    let (_, file) = halves(module);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let stem = if stem == "init" { "index" } else { stem };
    format!("{}{stem}.d.ts", &module[..module.len() - file.len()])
}

/// A glob or a path as someone wrote it, with forward slashes.
fn given(path: &str) -> String {
    let path = path.trim_start_matches("./");
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.to_owned()
    }
}

pub(crate) fn slashed(path: &Path) -> String {
    given(&path.to_string_lossy())
}

/// The folder of a path, and what's in it.
fn halves(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// Without the steps that go into a folder and out of it again.
fn tidy(path: &str) -> String {
    let mut steps: Vec<&str> = Vec::new();
    for step in path.split('/') {
        match step {
            "." => {}
            // Out of any folder is any folder again.
            ".." if steps.last() == Some(&"**") => {}
            ".." if steps.last().is_some_and(|last| !matches!(*last, ".." | "")) => {
                steps.pop();
            }
            step => steps.push(step),
        }
    }
    steps.join("/")
}

/// The globs that a module was made from. A shell may have turned one into all of its files.
fn origin(from: &BTreeSet<String>) -> String {
    let beside = |folder: &str| {
        (from.iter())
            .filter(|path| !is_glob(path) && halves(path).0 == folder)
            .count()
    };
    let globs: BTreeSet<String> = from
        .iter()
        .map(|path| match halves(path) {
            _ if is_glob(path) => path.clone(),
            (folder, _) if beside(folder) < 2 => path.clone(),
            ("", _) => "*.svg".to_owned(),
            (folder, _) => format!("{folder}/*.svg"),
        })
        .collect();
    globs.into_iter().collect::<Vec<_>>().join(", ")
}
