//! Checks an .svg before usvg reads it, as usvg leaves out what it doesn't know without saying so.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use simplecss::DeclarationTokenizer;
use svgtypes::{
    FilterValue, FilterValueListParser, FuncIRI, IRI, Length, LengthListParser, LengthUnit,
    NumberListParser, PathParser, ViewBox,
};
use usvg::roxmltree::{Document, Node, ParsingOptions};

use crate::colors;
use crate::compile::Problem;

/// How a filter mixes its colours.
const MIXING: &str = "color-interpolation-filters";

/// What comes out as paths and groups.
const DRAWN: &[&str] = &[
    "svg",
    "g",
    "defs",
    "symbol",
    "use",
    "switch",
    "a",
    "view",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
    "mask",
    "marker",
    "style",
    "text",
    "tspan",
    "textPath",
    "tref",
];
/// What's in these isn't looked at: notes, and what is only a problem where something uses it.
const SKIPPED: &[&str] = &[
    "title",
    "desc",
    "metadata",
    "filter",
    "pattern",
    "font",
    "font-face",
    "color-profile",
];
const MOVING: &[&str] = &[
    "animate",
    "animateColor",
    "animateMotion",
    "animateTransform",
    "set",
    "discard",
];
/// What a clip can be made of. Anything else in it counts for nothing.
const CLIPPING: &[&str] = &[
    "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text", "use", "title",
    "desc", "metadata",
];
/// CSS that changes the picture in a browser, and that usvg passes over. Of the <svg> itself, the size doesn't matter.
const ONLY_IN_CSS: &[&str] = &[
    "d",
    "x",
    "y",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "rotate",
    "scale",
    "translate",
    "offset",
    "offset-path",
    "perspective",
    "zoom",
    "backdrop-filter",
    "mask-image",
    "mask-border",
    "width",
    "height",
];
/// At-rules that change nothing here: a font comes from the config.
const HARMLESS_RULES: &[&str] = &["@font-face", "@charset", "@namespace"];

const SVG: &str = "http://www.w3.org/2000/svg";
const CURRENT: &str = "currentColor";
/// Two values for `currentColor`. What differs between the picture with one and with the other is `currentColor`.
pub const COLORS: [&str; 2] = ["#123456", "#fedcba"];

/// An .svg that's ready for usvg.
pub struct Source {
    pub text: String,
    /// Where the first of `COLORS` stands in it, if it uses `currentColor`.
    pub color: Option<Range<usize>>,
    /// The ids of its `<filter>`s, if it has filter functions too, such as `blur(2px)`.
    pub filters: Option<Vec<String>>,
}

pub fn read(svg: &str) -> Result<Source, Vec<Problem>> {
    let svg = spelled_as_usvg_knows(svg);
    let svg = without_quotes(&svg);
    let svg = colors::as_usvg_knows(&svg);
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let document = Document::parse_with_options(&svg, options).map_err(|error| {
        let (what, at) = (error.to_string(), error.pos());
        let what = what.strip_suffix(&format!(" at {at}")).unwrap_or(&what);
        vec![Problem::at(at.row, format!("it can't be read: {what}"))]
    })?;
    let root = document.root_element();
    if !is_svg(root) || root.tag_name().name() != "svg" {
        return Err(vec![Problem::at(1, "there's no <svg> in it")]);
    }

    let mut names: HashMap<&str, Vec<&str>> = HashMap::new();
    for node in root.descendants() {
        if let Some(id) = node.attribute("id") {
            names.entry(id).or_default().push(node.tag_name().name());
        }
    }
    let has_text = names_of(root).any(|name| name == "text");
    let has_wide_spaces = has_text
        && !svg.contains("\"preserve\"")
        && (root.descendants())
            .filter(|node| {
                node.is_text()
                    && node
                        .ancestors()
                        .any(|above| above.has_tag_name((SVG, "text")))
            })
            .filter_map(|node| node.text())
            .any(|text| text.contains("  ") || text.contains(['\n', '\t']));
    let mut check = Check {
        document: &document,
        svg: &svg,
        names,
        has_text,
        has_wide_spaces,
        has_functions: false,
        problems: Vec::new(),
    };
    check.elements(root);
    let sizes = check.size(root);
    let filters = check.has_functions.then(|| {
        let filters = root
            .descendants()
            .filter(|node| is_svg(*node) && node.tag_name().name() == "filter");
        (filters.filter_map(|node| node.attribute("id")))
            .map(str::to_owned)
            .collect()
    });
    if !check.problems.is_empty() {
        return Err(check.problems);
    }

    // A height and width other than those of the viewBox would stretch the picture.
    let mut edits: Vec<(Range<usize>, &str)> = sizes.into_iter().map(|size| (size, "")).collect();
    if svg.contains(CURRENT) {
        // First and important, it comes before any other `color` of the <svg>.
        let (at, before, after) = match root.attribute_node("style") {
            Some(style) => (style.range_value().start, "color:", " !important;"),
            None => {
                let name = root.range().start + 1;
                let is_end = |letter: char| letter.is_whitespace() || "/>".contains(letter);
                let length = svg[name..].find(is_end).unwrap_or(0);
                (name + length, " style=\"color:", "\"")
            }
        };
        edits.extend([before, COLORS[0], after].map(|text| (at..at, text)));
    }
    edits.sort_by_key(|(range, _)| range.start);

    let mut text = String::with_capacity(svg.len() + 32);
    let (mut from, mut color) = (0, None);
    for (range, new) in edits {
        text.push_str(&svg[from..range.start]);
        if new == COLORS[0] {
            color = Some(text.len()..text.len() + new.len());
        }
        text.push_str(new);
        from = range.end;
    }
    text.push_str(&svg[from..]);
    Ok(Source {
        text,
        color,
        filters,
    })
}

/// In CSS it may be spelled with any capitals.
fn spelled_as_usvg_knows(svg: &str) -> Cow<'_, str> {
    let size = CURRENT.len();
    let is_name_part = |at: Option<usize>| {
        at.and_then(|at| svg.as_bytes().get(at))
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    };
    let others: Vec<usize> = (svg.as_bytes().windows(size).enumerate())
        .filter(|(at, one)| {
            one.eq_ignore_ascii_case(CURRENT.as_bytes())
                && *one != CURRENT.as_bytes()
                && !is_name_part(at.checked_sub(1))
                && !is_name_part(Some(at + size))
        })
        .map(|(at, _)| at)
        .collect();
    if others.is_empty() {
        return svg.into();
    }
    let mut text = svg.to_owned();
    for at in others {
        text.replace_range(at..at + size, CURRENT);
    }
    text.into()
}

/// usvg can read `url("#a")`, but not in a `filter`.
fn without_quotes(svg: &str) -> Cow<'_, str> {
    const QUOTES: [&str; 6] = ["\"", "'", "&quot;", "&apos;", "&#34;", "&#39;"];
    let (mut text, mut from) = (String::new(), 0);
    for (at, open) in svg.match_indices("url(") {
        let inside = at + open.len();
        let Some((link, _)) = svg[inside..].split_once(')') else {
            break;
        };
        let bare = (QUOTES.iter())
            .find_map(|quote| link.trim().strip_prefix(quote)?.strip_suffix(quote))
            .map(str::trim)
            .filter(|bare| bare.starts_with('#') && !bare.contains(char::is_whitespace));
        if let Some(bare) = bare {
            text.push_str(&svg[from..inside]);
            text.push_str(bare);
            from = inside + link.len();
        }
    }
    if from == 0 {
        return svg.into();
    }
    text.push_str(&svg[from..]);
    text.into()
}

fn names_of<'a>(root: Node<'a, 'a>) -> impl Iterator<Item = &'a str> {
    root.descendants().map(|node| node.tag_name().name())
}

fn is_svg(node: Node) -> bool {
    matches!(node.tag_name().namespace(), None | Some(SVG))
}

fn is_hidden(node: Node) -> bool {
    node.attribute("display") == Some("none")
        || node.attribute("style").is_some_and(|style| {
            DeclarationTokenizer::from(style)
                .any(|one| one.name == "display" && one.value == "none")
        })
}

/// Something that's as it would be without it.
fn is_default(value: &str) -> bool {
    matches!(
        value,
        "none" | "auto" | "normal" | "inherit" | "initial" | "unset" | "revert"
    )
}

struct Check<'a> {
    document: &'a Document<'a>,
    svg: &'a str,
    /// The elements with each id.
    names: HashMap<&'a str, Vec<&'a str>>,
    has_text: bool,
    /// Which only show with `white-space: pre`.
    has_wide_spaces: bool,
    has_functions: bool,
    problems: Vec<Problem>,
}

impl<'a> Check<'a> {
    fn stop(&mut self, at: usize, what: impl Into<String>) {
        let what = what.into();
        // The first tells enough.
        if self.problems.iter().all(|other| other.what != what) {
            let line = self.document.text_pos_at(at).row;
            self.problems.push(Problem::at(line, what));
        }
    }

    fn elements(&mut self, root: Node<'a, 'a>) {
        let mut skipped = 0;
        for node in root.descendants().filter(Node::is_element) {
            let Range { start, end } = node.range();
            let tag = node.tag_name().name();
            if start < skipped {
                continue;
            }
            if tag == "filter" {
                for step in node.descendants() {
                    self.mixing(step);
                }
            }
            // An editor keeps its own notes in other namespaces, and what asks for an extension is never shown.
            if !is_svg(node)
                || SKIPPED.contains(&tag)
                || is_hidden(node) && !self.is_used(node)
                || node.has_attribute("requiredExtensions")
            {
                skipped = end;
            } else if !DRAWN.contains(&tag) {
                self.stop(start, match tag {
                    "image" => "an image can't be drawn: trace it into paths".to_owned(),
                    "script" => "a script can't run: take it out".to_owned(),
                    _ if MOVING.contains(&tag) => {
                        format!("a drawing can't move: take out the <{tag}>, and move it from the game")
                    }
                    "foreignObject" => "a <foreignObject> can't be drawn. It holds part of a web page, or a background blur from Figma: take it out".to_owned(),
                    _ => format!("a <{tag}> can't be drawn"),
                });
                skipped = end;
            } else {
                self.element(node, tag);
            }
        }
    }

    /// Whether something else may show a part of it.
    fn is_used(&self, hidden: Node<'a, 'a>) -> bool {
        hidden
            .descendants()
            .filter_map(|node| node.attribute("id"))
            .any(|id| {
                self.svg.match_indices(&format!("#{id}")).any(|(at, name)| {
                    !self.svg[at + name.len()..].starts_with(|letter: char| {
                        letter.is_alphanumeric() || "-_.:".contains(letter)
                    })
                })
            })
    }

    /// The one thing about a filter that isn't asked of what usvg made of it.
    fn mixing(&mut self, node: Node<'a, 'a>) {
        let at = node.range().start;
        let style = node.attribute("style").unwrap_or_default();
        let attributes = node
            .attributes()
            .map(|one| (one.name(), one.value().trim()));
        let declarations = DeclarationTokenizer::from(style).map(|one| (one.name, one.value));
        for (name, value) in attributes.chain(declarations) {
            if name == MIXING {
                self.property(name, value, at);
            }
        }
    }

    fn element(&mut self, node: Node<'a, 'a>, tag: &str) {
        let style = node.attribute("style").unwrap_or_default();
        let has = |name: &str, is_meant: fn(&str) -> bool| {
            DeclarationTokenizer::from(style).any(|one| one.name == name && is_meant(one.value))
        };
        if matches!(tag, "tspan" | "textPath" | "tref") {
            let is_faint = |value: &str| value.trim_end_matches('0').trim_end_matches('.') != "1";
            if node.attribute("opacity").is_some_and(is_faint) || has("opacity", is_faint) {
                self.stop(
                    node.range().start,
                    format!("the opacity of a <{tag}> can't be drawn: use fill-opacity"),
                );
            }
        }
        if tag.ends_with("Gradient") && has("transform", |value| !is_default(value)) {
            self.stop(
                node.range().start,
                "the transform of a gradient can't be read in CSS: put it in gradientTransform",
            );
        }
        for attribute in node.attributes() {
            let (at, value) = (attribute.range().start, attribute.value().trim());
            match attribute.name() {
                "style" => self.declarations(value, |_| at, node == self.document.root_element()),
                "href" if tag != "a" => self.href(tag, value, at),
                "d" if tag == "path" && value != "none" => {
                    if let Some(Err(error)) = PathParser::from(value).find(Result::is_err) {
                        self.stop(at, format!("its path can't be read: {error}"));
                    }
                }
                "points" => {
                    let numbers: Result<Vec<f64>, _> = NumberListParser::from(value).collect();
                    match numbers {
                        Err(error) => self.stop(at, format!("its points can't be read: {error}")),
                        Ok(numbers) if numbers.len() % 2 == 1 => {
                            self.stop(at, "its last point has an x and no y");
                        }
                        Ok(_) => {}
                    }
                }
                "gradientTransform" => {
                    let transform: Result<svgtypes::Transform, _> = value.parse();
                    if transform.is_ok_and(|it| it.a * it.d == it.b * it.c) {
                        self.stop(at, "its gradientTransform makes the gradient flat");
                    }
                }
                "systemLanguage" => self.stop(at, "what depends on a language can't be drawn"),
                // This one only works in CSS.
                "mix-blend-mode" => {}
                name => self.property(name, value, at),
            }
        }
        if tag == "clipPath" {
            for child in node
                .children()
                .filter(|child| child.is_element() && is_svg(*child))
            {
                let name = child.tag_name().name();
                if !CLIPPING.contains(&name) {
                    self.stop(
                        child.range().start,
                        format!("a <{name}> in a <clipPath> counts for nothing: take its shapes out of it"),
                    );
                }
            }
        }
        if tag == "style" {
            self.style_sheet(node);
        }
    }

    fn property(&mut self, name: &str, value: &str, at: usize) {
        if value == "auto" && name == MIXING {
            self.stop(
                at,
                format!("{name}: auto can be either: write sRGB or linearRGB"),
            );
        }
        if is_default(value) {
            return;
        }
        match name {
            "fill" | "stroke" if value.starts_with("url(") => {
                let end = value.find(')').map_or(value.len(), |end| end + 1);
                let kinds = ["linearGradient", "radialGradient"];
                self.link(name, &value[..end], &kinds, at);
            }
            "fill" | "stroke" if svgtypes::Paint::from_str(value).is_err() => {
                self.unknown_color(name, value, at);
            }
            "color" | "stop-color" | "flood-color"
                if value != CURRENT && value.parse::<svgtypes::Color>().is_err() =>
            {
                self.unknown_color(name, value, at);
            }
            "text-transform" | "text-shadow" | "font-variant" | "font-variant-caps"
            | "direction"
                if self.has_text && value != "ltr" =>
            {
                self.stop(
                    at,
                    format!("{name}: {value} can't be drawn: turn the text into paths"),
                );
            }
            "white-space" if self.has_wide_spaces && value != "nowrap" => {
                self.stop(
                    at,
                    format!("{name}: {value} can't be drawn: use xml:space=\"preserve\""),
                );
            }
            "mask-mode" | "mask-composite" if !matches!(value, "match-source" | "add") => {
                self.stop(at, format!("{name}: {value} can't be drawn"));
            }
            "clip-path" => self.link(name, value, &["clipPath"], at),
            "mask" => self.link(name, value, &["mask"], at),
            "marker" | "marker-start" | "marker-mid" | "marker-end" => {
                self.link(name, value, &["marker"], at);
            }
            "filter" => self.filter(value, at),
            "shape-rendering" | "color-interpolation" | MIXING => {
                // usvg knows only these, and takes no others for what they say.
                let known = [
                    "optimizeSpeed",
                    "crispEdges",
                    "geometricPrecision",
                    "sRGB",
                    "linearRGB",
                ];
                let meant = known.iter().find(|known| known.eq_ignore_ascii_case(value));
                if let Some(meant) = meant.filter(|meant| **meant != value) {
                    self.stop(
                        at,
                        format!("{name}: {value} can't be read: write it as {meant}"),
                    );
                }
            }
            "mix-blend-mode" => self.stop(at, "blending (mix-blend-mode) can't be drawn"),
            "vector-effect" => self.stop(at, format!("vector-effect: {value} can't be drawn")),
            "stroke-linejoin" if matches!(value, "miter-clip" | "arcs") => {
                self.stop(
                    at,
                    format!("stroke-linejoin: {value} can't be drawn: use miter, round or bevel"),
                );
            }
            "stroke-dasharray" => {
                if let Some(Err(error)) = LengthListParser::from(value).find(Result::is_err) {
                    self.stop(at, format!("its stroke-dasharray can't be read: {error}"));
                }
            }
            "transform-box" if value != "view-box" => {
                self.stop(
                    at,
                    format!(
                        "transform-box: {value} can't be drawn: put the numbers in `transform`"
                    ),
                );
            }
            _ => {}
        }
    }

    fn filter(&mut self, value: &str, at: usize) {
        for one in FilterValueListParser::from(value) {
            match one {
                Ok(FilterValue::Url(id)) => {
                    self.link("filter", &format!("url(#{id})"), &["filter"], at);
                }
                Ok(one) => {
                    self.has_functions = true;
                    let lengths = match one {
                        FilterValue::Blur(blur) => vec![blur],
                        FilterValue::DropShadow {
                            dx, dy, std_dev, ..
                        } => vec![dx, dy, std_dev],
                        _ => Vec::new(),
                    };
                    let is_bare = |it: &Length| it.unit == LengthUnit::None && it.number != 0.0;
                    if let Some(length) = lengths.into_iter().find(is_bare) {
                        let number = length.number;
                        self.stop(
                            at,
                            format!("filter: {value} does nothing in a browser: {number} needs a unit, as in {number}px"),
                        );
                    }
                }
                // That says what's wrong with a link out of the file.
                Err(_) if value.starts_with("url(") && !value.starts_with("url(#") => {
                    self.link("filter", value, &["filter"], at);
                }
                Err(error) => self.stop(at, format!("filter: {value} can't be read: {error}")),
            }
        }
    }

    fn unknown_color(&mut self, name: &str, value: &str, at: usize) {
        // That counts for nothing, as in a browser.
        if value.is_empty() {
            return;
        }
        self.stop(
            at,
            format!("{name}: {value} can't be read: write the colour as #rrggbb"),
        );
    }

    /// Something that has to lead to one of these kinds of elements.
    fn link(&mut self, name: &str, value: &str, kinds: &[&str], at: usize) {
        let Ok(FuncIRI(id)) = FuncIRI::from_str(value) else {
            let what = if value.starts_with("url(") {
                "leads out of the file: put what it uses in the file itself"
            } else {
                "can't be drawn"
            };
            return self.stop(at, format!("{name}: {value} {what}"));
        };
        match self.names.get(id).map(Vec::as_slice) {
            None => self.stop(at, nothing(id)),
            Some(["pattern"]) => self.stop(at, "a pattern can't be drawn"),
            Some([kind]) if kinds.contains(kind) => {}
            Some([kind]) => self.stop(
                at,
                format!("\"{id}\" is a <{kind}>, which can't be a {name}"),
            ),
            Some(_) => self.stop(
                at,
                format!("there are two things called \"{id}\" in it: rename one"),
            ),
        }
    }

    fn href(&mut self, tag: &str, value: &str, at: usize) {
        match IRI::from_str(value) {
            Err(_) => self.stop(
                at,
                format!("the <{tag}> uses {value}, outside the file: put that in the file itself"),
            ),
            Ok(IRI(id)) if !self.names.contains_key(id) => self.stop(at, nothing(id)),
            Ok(_) => {}
        }
    }

    fn style_sheet(&mut self, style: Node<'a, 'a>) {
        if style
            .attribute("media")
            .is_some_and(|media| !matches!(media, "" | "all" | "screen"))
        {
            self.stop(
                style.range().start,
                "a <style> with `media` can't be followed: take it out",
            );
        }
        for text in style.children().filter(Node::is_text) {
            let css = without_notes(text.text().unwrap_or_default());
            let start = text.range().start;
            let mut from = 0;
            while let Some(stop) = css[from..].find(['{', ';']) {
                let (stop, before) = (from + stop, css[from..from + stop].trim());
                let is_block = css.as_bytes()[stop] == b'{';
                let end = if is_block {
                    end_of_block(&css, stop)
                } else {
                    stop
                };
                // Close enough, also when what's before it is written with entities.
                let at = |offset: usize| (start + from + offset).min(text.range().end);
                let rule = before.split_whitespace().next().unwrap_or_default();
                if rule == "@keyframes" {
                    self.stop(at(0), "a drawing can't move: take out the @keyframes");
                } else if rule.starts_with('@') {
                    if !HARMLESS_RULES.contains(&rule) {
                        self.stop(
                            at(0),
                            format!("{rule} in its <style> can't be followed: take it out"),
                        );
                    }
                } else if is_block {
                    self.declarations(
                        &css[stop + 1..end],
                        |offset| at(stop + 1 - from + offset),
                        before == "svg",
                    );
                }
                from = (end + 1).min(css.len());
            }
        }
    }

    fn declarations(&mut self, css: &str, at: impl Fn(usize) -> usize, is_root: bool) {
        let css = without_notes(css);
        let mut count = 0;
        for one in DeclarationTokenizer::from(&*css) {
            count += 1;
            let at = at(one.name.as_ptr() as usize - css.as_ptr() as usize);
            let value = one.value;
            match one.name {
                name if name.contains(|letter: char| letter.is_ascii_uppercase()) => {
                    self.stop(
                        at,
                        format!("{name} can't be read: write it in small letters"),
                    );
                }
                // usvg reads only what an attribute may have, without units.
                "transform"
                    if !is_default(value) && value.parse::<svgtypes::Transform>().is_err() =>
                {
                    self.stop(at, format!("transform: {value} can't be read in CSS: put it in an attribute, such as transform=\"rotate(20)\""));
                }
                name if name.starts_with("animation") && !is_default(value) => {
                    self.stop(at, "a drawing can't move: take out the `animation`");
                }
                name if ONLY_IN_CSS.contains(&name) && !is_root && !is_default(value) => {
                    self.stop(
                        at,
                        format!("{name}: {value} in CSS can't be drawn: put it in an attribute"),
                    );
                }
                "background" | "background-image"
                    if is_root && !is_default(value) && value != "transparent" =>
                {
                    self.stop(
                        at,
                        "its background can't be drawn: use background-color, or a <rect>",
                    );
                }
                name => self.property(name, value, at),
            }
        }
        // It stops at the first one that it can't read, and doesn't tell.
        if count < pieces(&css) {
            self.stop(
                at(0),
                format!(
                    "its CSS can't be read after \"{}\"",
                    self.last_read(&css, count)
                ),
            );
        }
    }

    fn last_read(&self, css: &str, count: usize) -> String {
        match count
            .checked_sub(1)
            .and_then(|last| DeclarationTokenizer::from(css).nth(last))
        {
            Some(last) => format!("{}:{}", last.name, last.value),
            None => "style=".to_owned(),
        }
    }

    /// Where its size is written, when the viewBox says it as well.
    fn size(&mut self, root: Node<'a, 'a>) -> Vec<Range<usize>> {
        let start = root.range().start;
        let sides = ["width", "height"].map(|side| root.attribute_node(side));
        if let Some(view) = root.attribute("viewBox") {
            if view.parse::<ViewBox>().is_err() {
                self.stop(start, "its viewBox can't be read: it takes four numbers, such as viewBox=\"0 0 24 24\"");
            }
            return sides.iter().flatten().map(|side| side.range()).collect();
        }
        let is_clear = sides.iter().all(|side| {
            side.and_then(|side| side.value().parse::<Length>().ok())
                .is_some_and(|length| length.unit != LengthUnit::Percent && length.number > 0.0)
        });
        if !is_clear {
            self.stop(
                start,
                "it has no size: give its <svg> a viewBox, such as viewBox=\"0 0 24 24\"",
            );
        }
        Vec::new()
    }
}

fn nothing(id: &str) -> String {
    format!("there's nothing called \"{id}\" in it")
}

/// Where the block that opens at `start` closes.
fn end_of_block(css: &str, start: usize) -> usize {
    let mut open = 0;
    for (at, letter) in css[start..].bytes().enumerate() {
        match letter {
            b'{' => open += 1,
            b'}' if open == 1 => return start + at,
            b'}' => open -= 1,
            _ => {}
        }
    }
    css.len()
}

/// With spaces where the comments were, so that everything stays where it is.
fn without_notes(css: &str) -> Cow<'_, str> {
    let mut left = Cow::Borrowed(css);
    while let Some(start) = left.find("/*") {
        let end = left[start + 2..]
            .find("*/")
            .map_or(left.len(), |end| start + end + 4);
        left.to_mut()
            .replace_range(start..end, &" ".repeat(end - start));
    }
    left
}

/// How many declarations there should be in some CSS.
fn pieces(css: &str) -> usize {
    let (mut count, mut is_empty, mut depth, mut quote) = (0, true, 0, None);
    for letter in css.chars() {
        match (quote, letter) {
            (Some(open), _) if letter == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(letter),
            (None, '(') => depth += 1,
            (None, ')') => depth -= 1,
            (None, ';') if depth <= 0 => {
                count += usize::from(!is_empty);
                is_empty = true;
                continue;
            }
            _ => {}
        }
        is_empty &= letter.is_whitespace();
    }
    count + usize::from(!is_empty)
}
