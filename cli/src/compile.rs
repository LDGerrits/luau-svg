use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::convert::convert;
use crate::drawing::Drawing;
use crate::fonts::{Finder, Fonts, NO_FAMILY};
use crate::heard::listen;
use crate::source::{self, COLORS};

/// Luau can read no more tables in one another.
const MOST_GROUPS: usize = 400;

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub fonts: Fonts,
}

/// Everything in one .svg that can't be drawn. There's always at least one thing.
#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    pub problems: Vec<Problem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub line: Option<u32>,
    pub what: String,
}

impl Problem {
    pub(crate) fn at(line: u32, what: impl Into<String>) -> Problem {
        Problem {
            line: Some(line),
            what: what.into(),
        }
    }

    pub(crate) fn somewhere(what: impl Into<String>) -> Problem {
        Problem {
            line: None,
            what: what.into(),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        match self.line {
            Some(line) => write!(to, "line {line}: {}", self.what),
            None => to.write_str(&self.what),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        for (index, problem) in self.problems.iter().enumerate() {
            let before = if index > 0 { "\n" } else { "" };
            write!(to, "{before}{problem}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

impl From<Vec<Problem>> for Error {
    fn from(problems: Vec<Problem>) -> Self {
        Error { problems }
    }
}

/// Turns the text of an .svg into what the runtime draws, or says all that the runtime can't.
///
/// The first call sets the logger of the `log` crate, as that's the only way to hear what usvg leaves out. In a program
/// that has a logger already, every call is an error.
pub fn compile(svg: &str, options: &Options) -> Result<Drawing, Error> {
    let source = source::read(svg)?;
    let finder = Finder::new(&options.fonts);
    let (tree, heard) = listen(|| parse(&source.text, &finder)).ok_or_else(|| {
        vec![Problem::somewhere(
            "this program has a logger of its own, so what usvg leaves out can't be heard",
        )]
    })?;
    let tree = tree?;

    let filters = source.filters.as_deref();
    let others = match source.color {
        Some(at) => {
            let mut text = source.text.clone();
            text.replace_range(at, COLORS[1]);
            convert(&parse(&text, &finder)?, &[], filters).colors
        }
        None => Vec::new(),
    };
    let converted = convert(&tree, &others, filters);

    let missing = finder.missing();
    let heard = (heard.iter()).filter(|what| !is_known(what, !missing.is_empty()));
    let mut problems: Vec<Problem> = Vec::new();
    for what in (missing.iter().cloned())
        .chain(heard.map(|what| as_said_here(what)))
        .chain(converted.problems)
    {
        let problem = Problem::somewhere(what);
        if !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    if converted.drawing.depth() > MOST_GROUPS {
        problems.push(Problem::somewhere(format!(
            "more than {MOST_GROUPS} groups in one another can't be drawn"
        )));
    }
    if problems.is_empty() && converted.drawing.shapes.is_empty() {
        problems.push(Problem::somewhere("there's nothing in it to see"));
    }
    if problems.is_empty() {
        Ok(converted.drawing)
    } else {
        Err(problems.into())
    }
}

fn parse(text: &str, fonts: &Finder) -> Result<usvg::Tree, Vec<Problem>> {
    let options = usvg::Options {
        // What text without a font is in.
        font_family: NO_FAMILY.to_owned(),
        ..usvg::Options::default()
    };
    let resolvers = usvg::Resolvers {
        font: fonts,
        ..usvg::Resolvers::default()
    };
    // It has been seen to panic, on letters that one font makes of more pieces than another.
    catch_unwind(AssertUnwindSafe(|| {
        usvg::Tree::from_str(text, &options, &resolvers)
    }))
    .map_err(|_| "usvg can't read it, which is a mistake in usvg".to_owned())
    .and_then(|read| read.map_err(|error| format!("it can't be read: {error}")))
    .map_err(|what| vec![Problem::somewhere(what)])
}

/// What's said of it already, or what no browser would draw either, such as a <rect> without a width.
fn is_known(heard: &str, is_font_missing: bool) -> bool {
    heard.starts_with("The @")
        || heard.contains(" has an invalid '") && heard.ends_with("Skipped.")
        || heard.ends_with("has less than 2 points. Skipped.")
        || heard.ends_with(" value: 'normal'.")
        || heard.ends_with(" value: 'auto'.")
        || heard.ends_with("transform value: 'none'.")
        || heard.contains(" value: ''")
        || is_font_missing && heard.starts_with("No match for")
}

fn as_said_here(heard: &str) -> String {
    if let Some((letter, _)) = heard
        .strip_prefix("No fonts with a ")
        .and_then(|rest| rest.rsplit_once('/'))
    {
        return format!(
            "no font of this text has the letter {letter}: add one to its font-family, and its file to `fonts`"
        );
    }
    if heard.starts_with("Filter") && heard.contains("invalid region")
        || heard.contains("zero-sized")
    {
        return "a filter can't be drawn on a line that's straight across or down: use a <filter> with filterUnits=\"userSpaceOnUse\", and an x, y, width and height".to_owned();
    }
    let what = heard.trim_end_matches(" Skipped.").trim_end_matches('.');
    let mut letters = what.chars();
    match letters.next() {
        Some(first) => first.to_lowercase().chain(letters).collect(),
        None => String::new(),
    }
}
