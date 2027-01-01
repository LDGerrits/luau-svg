#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use luau_svg::icons;
use luau_svg::project::{CONFIG, Config, Project, Rgb, Source, find_config};
use luau_svg::start::start;
use luau_svg::watch::Watch;
use pico_args::Arguments;
use serde::de::DeserializeOwned;
use serde::de::value::{Error, StrDeserializer};

const HELP: &str = "\
Compiles .svg files into a module that luau-svg draws in a Roblox game.

  luau-svg init                          writes a luau-svg.toml to begin with
  luau-svg                               writes what luau-svg.toml lists, here or in a folder above
  luau-svg add lucide:heart lucide:star  fetches icons, from all that are on icon-sets.iconify.design
  luau-svg icons/*.svg -o icons.luau     without a luau-svg.toml

  --check              write nothing, and fail when a module is out of date
  --watch              stay, and write again when something changes
  --poll               with --watch: look for changes, for a drive that doesn't tell of them
  --config <file>      another file than luau-svg.toml

Without a luau-svg.toml:
  -o, --output <file>  the module. {dir} in it is the folder of each .svg
  --language <name>    luau (the default) or roblox-ts
  --names <name>       camel (the default), pascal, snake or file
  --font <file>        a font that text may use, as often as needed
  --current-color <c>  a colour in them that becomes currentColor, such as \"#000\"

With add:
  --to <folder>        where they go, from the folder of luau-svg.toml. It has to be said when its drawings are in several

  -h, --help
  -V, --version";

/// Something is wrong with the drawings, or they're out of date.
const MISTAKE: u8 = 1;
/// Something is wrong with the config or with how it was called.
const USAGE: u8 = 2;

const UP_TO_DATE: &str = "everything is up to date";

struct Call {
    from: Origin,
    check: bool,
    watch: bool,
    poll: bool,
}

/// Where the project is described.
enum Origin {
    File(PathBuf),
    Arguments(Config),
}

fn main() -> ExitCode {
    let mut arguments = Arguments::from_env();
    if arguments.contains(["-h", "--help"]) {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if arguments.contains(["-V", "--version"]) {
        println!("luau-svg {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    match arguments.clone().subcommand().ok().flatten().as_deref() {
        Some("add") => {
            return ExitCode::from(add(arguments).unwrap_or_else(|problem| usage(&problem)));
        }
        Some("init") => {
            return ExitCode::from(init(arguments).unwrap_or_else(|problem| usage(&problem)));
        }
        Some("help") => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    match read(arguments) {
        Ok(call) if call.watch => watch(&call),
        Ok(call) => ExitCode::from(call.from.project().map_or_else(
            |problem| usage(&problem),
            |project| once(&project, call.check),
        )),
        Err(problem) => {
            usage(&format!("{problem}\nSee luau-svg --help"));
            ExitCode::from(USAGE)
        }
    }
}

fn init(mut arguments: Arguments) -> Result<u8, String> {
    arguments.subcommand().map_err(|error| error.to_string())?;
    if let Some(other) = rest(arguments)?.first() {
        return Err(format!("init takes nothing else, such as {other}"));
    }
    let started = start(Path::new("."))?;
    let language = if started.is_roblox_ts {
        "roblox-ts"
    } else {
        "Luau"
    };
    println!("{CONFIG}: written, for {language}");
    if started.has_some {
        println!("It takes the icons in {}. Now run luau-svg", started.icons);
    } else {
        println!(
            "Put .svg files in {} and run luau-svg, or fetch some: luau-svg add lucide:heart lucide:star",
            started.icons
        );
    }
    Ok(0)
}

/// Fetches icons, and writes the modules that they go in.
fn add(mut arguments: Arguments) -> Result<u8, String> {
    let said = |error: pico_args::Error| error.to_string();
    arguments.subcommand().map_err(said)?;
    let config: Option<PathBuf> = arguments.opt_value_from_str("--config").map_err(said)?;
    let to: Option<String> = arguments.opt_value_from_str("--to").map_err(said)?;
    let icons = rest(arguments)?;
    if icons.is_empty() {
        return Err("which icons? For example: luau-svg add lucide:heart".to_owned());
    }
    let project = Project::load(&config_from(config)?)?;
    let folder = to
        .map(|to| project.within(&to))
        .or_else(|| project.home())
        .ok_or_else(|| {
            format!("{CONFIG} has drawings in more than one folder. Say which with --to <folder>")
        })?;
    let api = std::env::var("ICONIFY_API").unwrap_or_else(|_| icons::API.to_owned());
    let added = icons::add(
        api.trim_end_matches('/'),
        &icons,
        &project.folder,
        folder.trim_end_matches('/'),
    );
    let mut mistakes = added.mistakes;
    for (file, credit) in &added.files {
        println!("{file}: {}, from {credit}", project.name_of(file));
        if !project.has(file) {
            mistakes.push(format!(
                "{file}: no input in {CONFIG} finds it, so it's in no module"
            ));
        }
    }
    for problem in mistakes.iter().chain(&added.duties) {
        eprintln!("{problem}");
    }
    let (built, _) = write(&project, false);
    Ok(if mistakes.is_empty() { built } else { MISTAKE })
}

/// What's left of the arguments, without options.
fn rest(arguments: Arguments) -> Result<Vec<String>, String> {
    let mut rest = Vec::new();
    for argument in arguments.finish() {
        let argument = argument
            .into_string()
            .map_err(|argument| format!("{} isn't in UTF-8", argument.display()))?;
        if argument.starts_with('-') {
            return Err(format!("there's no {argument}"));
        }
        rest.push(argument);
    }
    Ok(rest)
}

/// The one that was named, or the nearest.
fn config_from(named: Option<PathBuf>) -> Result<PathBuf, String> {
    let here = std::env::current_dir().map_err(|error| error.to_string())?;
    let found = named.or_else(|| find_config(&here)).ok_or_else(|| {
        format!(
            "there's no {CONFIG} here or in a folder above. To begin with one, run luau-svg init"
        )
    })?;
    // Seen from here it's a shorter name, and that's what the mistakes begin with.
    Ok(found
        .strip_prefix(&here)
        .map(Path::to_owned)
        .unwrap_or(found))
}

fn usage(problem: &str) -> u8 {
    eprintln!("{problem}");
    USAGE
}

fn read(mut arguments: Arguments) -> Result<Call, String> {
    let said = |error: pico_args::Error| error.to_string();
    let check = arguments.contains("--check");
    let watch = arguments.contains("--watch");
    let poll = arguments.contains("--poll");
    let config: Option<PathBuf> = arguments.opt_value_from_str("--config").map_err(said)?;
    let output: Option<String> = arguments
        .opt_value_from_str(["-o", "--output"])
        .map_err(said)?;
    let language = arguments
        .opt_value_from_fn("--language", one_of)
        .map_err(said)?;
    let names = arguments
        .opt_value_from_fn("--names", one_of)
        .map_err(said)?;
    let fonts: Vec<String> = arguments.values_from_str("--font").map_err(said)?;
    let current_color = arguments
        .opt_value_from_fn("--current-color", |color| Rgb::try_from(color.to_owned()))
        .map_err(said)?;
    let inputs = rest(arguments)?;
    if check && watch {
        return Err("--check and --watch don't go together".to_owned());
    }

    let has_own = output.is_some()
        || language.is_some()
        || names.is_some()
        || !fonts.is_empty()
        || current_color.is_some();
    let from = if inputs.is_empty() {
        if has_own {
            return Err("those options are for when you name .svg files. Otherwise, write them in luau-svg.toml".to_owned());
        }
        Origin::File(config_from(config)?)
    } else {
        if config.is_some() {
            return Err("name .svg files or a --config, not both".to_owned());
        }
        if let [word] = &inputs[..]
            && !word.contains(['.', '/', '*'])
        {
            return Err(format!("there's no luau-svg {word}"));
        }
        let output = output.ok_or("where should they go? Add -o icons.luau")?;
        Origin::Arguments(Config {
            language: language.unwrap_or_default(),
            names: names.unwrap_or_default(),
            fonts,
            drawings: inputs
                .into_iter()
                .map(|input| Source {
                    input,
                    output: output.clone(),
                    current_color,
                })
                .collect(),
        })
    };
    Ok(Call {
        from,
        check,
        watch,
        poll,
    })
}

/// One of the names that the config takes for it.
fn one_of<T: DeserializeOwned>(name: &str) -> Result<T, Error> {
    T::deserialize(StrDeserializer::new(name))
}

impl Origin {
    fn project(&self) -> Result<Project, String> {
        match self {
            Origin::File(file) => Project::load(file),
            Origin::Arguments(config) => Ok(Project {
                folder: PathBuf::new(),
                config: config.clone(),
            }),
        }
    }
}

/// And says so when there was nothing to do.
fn once(project: &Project, check: bool) -> u8 {
    let (code, has_written) = write(project, check);
    if code == 0 && !has_written {
        println!("{UP_TO_DATE}");
    }
    code
}

/// How it ended, and whether it wrote anything.
fn write(project: &Project, check: bool) -> (u8, bool) {
    let built = match project.build() {
        Ok(built) => built,
        Err(problem) => return (usage(&problem), false),
    };
    let mut has_written = false;
    let mut mistakes = built.mistakes;
    for path in built.leftovers {
        let problem = format!("{path}: luau-svg writes it no more, so delete it");
        if check {
            mistakes.push(problem);
        } else {
            eprintln!("{problem}");
        }
    }
    for module in &built.modules {
        if check {
            if let Some(path) = module.stale(&project.folder) {
                mistakes.push(format!("{path} is out of date: run luau-svg"));
            }
            continue;
        }
        match module.write(&project.folder) {
            Ok(true) => {
                has_written = true;
                let drawings = if module.count == 1 {
                    "drawing"
                } else {
                    "drawings"
                };
                println!("{}: wrote {} {drawings}", module.path, module.count);
            }
            Ok(false) => {}
            Err(problem) => mistakes.push(problem),
        }
    }
    for problem in mistakes
        .iter()
        .chain(built.hints.iter().filter(|_| has_written))
    {
        eprintln!("{problem}");
    }
    let code = if mistakes.is_empty() { 0 } else { MISTAKE };
    (code, has_written)
}

fn watch(call: &Call) -> ExitCode {
    println!("watching: stop with Ctrl+C");
    let mut was_wrong = false;
    loop {
        let project = call.from.project();
        let config = match &call.from {
            Origin::File(file) => Some(file.as_path()),
            Origin::Arguments(_) => None,
        };
        // First, so that it sees what changes while the project is being built.
        let watch = match Watch::new(project.as_ref().ok(), config, call.poll) {
            Ok(watch) => watch,
            Err(problem) => {
                eprintln!("{problem}");
                return ExitCode::from(USAGE);
            }
        };
        let (code, has_written) = match project {
            Ok(project) => write(&project, false),
            Err(problem) => (usage(&problem), false),
        };
        if was_wrong && code == 0 && !has_written {
            println!("{UP_TO_DATE}");
        }
        was_wrong = code != 0;
        watch.wait();
    }
}
