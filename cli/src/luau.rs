//! Writes drawings as a Luau module. The same drawings always give the same text.

use std::collections::HashMap;
use std::fmt::Display;

use crate::drawing::*;

/// A module that returns the drawings by name. `from` says in its first lines what it was made from.
pub fn module(from: &str, drawings: &[(String, Drawing)]) -> String {
    let gradients = shared_gradients(drawings);
    let mut text = format!(
        "--!strict\n-- {}\n-- stylua: ignore start\n\n{}\n",
        notice(from),
        include_str!("types.luau")
    );
    if !gradients.is_empty() {
        text += "local gradients: { [string]: LinearGradient | RadialGradient } = {\n";
        for (gradient, name) in &gradients {
            add(&mut text, 1, &format!("{} = {gradient},", key(name)));
        }
        text += "}\n\n";
    }
    let gradients: Shared = gradients.into_iter().collect();
    text += "return table.freeze({\n";
    for (name, drawing) in drawings {
        add(&mut text, 1, &format!("{} = {{", key(name)));
        add(&mut text, 2, &format!("width = {},", drawing.width));
        add(&mut text, 2, &format!("height = {},", drawing.height));
        add(&mut text, 2, "shapes = {");
        nodes(&mut text, 3, &drawing.shapes, &gradients);
        add(&mut text, 2, "},");
        add(&mut text, 1, "} :: Drawing,");
    }
    text += "})\n";
    text
}

/// Each group is two deeper than the one it's in.
const DEPTH_OF_A_FUNCTION: usize = 16;

const WRITTEN: &str = "Written by luau-svg from ";

/// Whether this is the text of a module, or of its types.
pub(crate) fn is_ours(text: &str) -> bool {
    text.lines().take(2).any(|line| line.contains(WRITTEN))
}

pub(crate) fn notice(from: &str) -> String {
    format!(
        "{WRITTEN}{}. Change those, not this.",
        from.replace(char::is_control, " ")
    )
}

pub(crate) fn add(text: &mut String, depth: usize, line: &str) {
    for _ in 0..depth {
        text.push('\t');
    }
    text.push_str(line);
    text.push('\n');
}

/// What the gradients are called that are in a module more than once.
type Shared = HashMap<String, String>;

/// In the order in which they're met. Each is called after the first drawing that has it.
fn shared_gradients(drawings: &[(String, Drawing)]) -> Vec<(String, String)> {
    let mut met: Vec<(String, &str)> = Vec::new();
    for (name, drawing) in drawings {
        each_gradient(&drawing.shapes, &mut |gradient| met.push((gradient, name)));
    }
    let mut times: HashMap<&str, usize> = HashMap::new();
    for (gradient, _) in &met {
        *times.entry(gradient).or_default() += 1;
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut shared: Vec<(String, String)> = Vec::new();
    for (gradient, drawing) in &met {
        if times
            .remove(gradient.as_str())
            .is_some_and(|times| times > 1)
        {
            let count = counts.entry(drawing).or_default();
            *count += 1;
            shared.push((gradient.clone(), format!("{drawing}_{count}")));
        }
    }
    shared
}

fn each_gradient(nodes: &[Node], meet: &mut impl FnMut(String)) {
    for node in nodes {
        match node {
            Node::Group(group) => {
                each_gradient(group.mask.as_ref().map_or(&[], |mask| &mask.shapes), meet);
                each_gradient(&group.shapes, meet);
            }
            Node::Shape(shape) => {
                let line = shape.stroke.as_ref().map(|stroke| &stroke.paint);
                for paint in shape.fill.iter().chain(line) {
                    if !matches!(paint, Paint::Color(_)) {
                        meet(paint_text(paint));
                    }
                }
            }
        }
    }
}

fn nodes(text: &mut String, depth: usize, all: &[Node], shared: &Shared) {
    for node in all {
        match node {
            Node::Shape(shape) => add(text, depth, &format!("{},", shape_text(shape, shared))),
            Node::Group(group) => {
                add(text, depth, "{");
                if !group.shadows.is_empty() {
                    add(text, depth + 1, "shadows = {");
                    for shadow in &group.shadows {
                        add(text, depth + 2, &format!("{},", shadow_text(shadow)));
                    }
                    add(text, depth + 1, "},");
                }
                if group.shadow_only {
                    add(text, depth + 1, "shadowOnly = true,");
                }
                for (name, size) in [("spread", group.spread), ("blur", group.blur)] {
                    if size != [0.0; 2] {
                        add(text, depth + 1, &format!("{name} = {},", size_text(size)));
                    }
                }
                if group.linear {
                    add(
                        text,
                        depth + 1,
                        "colorInterpolationFilters = \"linearRGB\",",
                    );
                }
                if group.opacity != 1.0 {
                    add(text, depth + 1, &format!("opacity = {},", group.opacity));
                }
                if let Some(mask) = &group.mask {
                    list_of_nodes(text, depth + 1, "mask", &mask.shapes, shared);
                    let kind = match mask.kind {
                        MaskType::Alpha => None,
                        MaskType::Luminance => Some("luminance"),
                        MaskType::LinearLuminance => Some("linearLuminance"),
                    };
                    if let Some(kind) = kind {
                        add(text, depth + 1, &format!("maskType = \"{kind}\","));
                    }
                }
                if let Some(transform) = &group.transform {
                    add(
                        text,
                        depth + 1,
                        &format!("transform = {},", list(transform)),
                    );
                }
                list_of_nodes(text, depth + 1, "shapes", &group.shapes, shared);
                add(text, depth, "},");
            }
        }
    }
}

/// Luau keeps what it has of every table that it's still in, in the 255 registers of a function. So one that's deep in others
/// gets a function of its own.
fn list_of_nodes(text: &mut String, depth: usize, name: &str, all: &[Node], shared: &Shared) {
    let is_apart = depth.is_multiple_of(DEPTH_OF_A_FUNCTION);
    let (open, close) = if is_apart {
        ("(function(): { Node } return {", "} end)(),")
    } else {
        ("{", "},")
    };
    add(text, depth, &format!("{name} = {open}"));
    nodes(text, depth + 1, all, shared);
    add(text, depth, close);
}

/// A table of what isn't as it would be without it.
#[derive(Default)]
struct Fields(Vec<String>);

impl Fields {
    fn add(&mut self, name: &str, value: impl Display) {
        self.0.push(format!("{name} = {value}"));
    }

    fn add_number(&mut self, name: &str, value: f64, without: f64) {
        if value != without {
            self.add(name, value);
        }
    }

    fn add_transform(&mut self, name: &str, transform: Option<&Transform>) {
        if let Some(transform) = transform {
            self.add(name, list(transform));
        }
    }

    fn text(self) -> String {
        format!("{{ {} }}", self.0.join(", "))
    }
}

fn shadow_text(shadow: &Shadow) -> String {
    let mut fields = Fields::default();
    fields.add("color", color_text(shadow.color));
    fields.add_number("opacity", shadow.opacity, 1.0);
    fields.add_number("x", shadow.x, 0.0);
    fields.add_number("y", shadow.y, 0.0);
    for (name, size) in [("spread", shadow.spread), ("blur", shadow.blur)] {
        if size != [0.0; 2] {
            fields.add(name, size_text(size));
        }
    }
    for (name, is_set) in [
        ("inset", shadow.inner),
        ("solid", shadow.solid),
        ("knockout", shadow.knockout),
    ] {
        if is_set {
            fields.add(name, true);
        }
    }
    fields.text()
}

fn shape_text(shape: &Shape, shared: &Shared) -> String {
    let painted = |paint: &Paint| {
        let text = paint_text(paint);
        match shared.get(&text) {
            Some(name) if is_word(name) => format!("gradients.{name}"),
            Some(name) => format!("gradients[{}]", quoted(name)),
            None => text,
        }
    };
    let mut fields = Fields::default();
    if let Some(id) = &shape.id {
        fields.add("id", quoted(id));
    }
    fields.add("d", quoted(&shape.path));
    if let Some(fill) = &shape.fill {
        fields.add("fill", painted(fill));
        if shape.even_odd {
            fields.add("fillRule", "\"evenodd\"");
        }
    }
    if let Some(stroke) = &shape.stroke {
        fields.add("stroke", painted(&stroke.paint));
        fields.add_number("strokeWidth", stroke.width, 1.0);
        match stroke.cap {
            Cap::Butt => {}
            Cap::Round => fields.add("strokeLinecap", "\"round\""),
            Cap::Square => fields.add("strokeLinecap", "\"square\""),
        }
        match stroke.join {
            Join::Miter => fields.add_number("strokeMiterlimit", stroke.miter_limit, 4.0),
            Join::Round => fields.add("strokeLinejoin", "\"round\""),
            Join::Bevel => fields.add("strokeLinejoin", "\"bevel\""),
        }
        if !stroke.dashes.is_empty() {
            fields.add("strokeDasharray", list(&stroke.dashes));
            fields.add_number("strokeDashoffset", stroke.dash_offset, 0.0);
        }
    }
    fields.add_number("opacity", shape.opacity, 1.0);
    if shape.crisp {
        fields.add("shapeRendering", "\"crispEdges\"");
    }
    fields.add_transform("transform", shape.transform.as_ref());
    fields.text()
}

fn paint_text(paint: &Paint) -> String {
    let mut fields = Fields::default();
    let (stops, spread, linear, transform) = match paint {
        Paint::Color(color) => return color_text(*color),
        Paint::Linear(LinearGradient {
            x1,
            y1,
            x2,
            y2,
            stops,
            spread,
            linear,
        }) => {
            fields.add("type", "\"linear\"");
            for (name, number) in [("x1", x1), ("y1", y1), ("x2", x2), ("y2", y2)] {
                fields.add(name, number);
            }
            (stops, spread, linear, None)
        }
        Paint::Radial(RadialGradient {
            cx,
            cy,
            r,
            fx,
            fy,
            fr,
            stops,
            spread,
            linear,
            transform,
        }) => {
            fields.add("type", "\"radial\"");
            for (name, number) in [("cx", cx), ("cy", cy), ("r", r)] {
                fields.add(name, number);
            }
            fields.add_number("fx", *fx, *cx);
            fields.add_number("fy", *fy, *cy);
            fields.add_number("fr", *fr, 0.0);
            (stops, spread, linear, transform.as_ref())
        }
    };
    let stops: Vec<String> = stops
        .iter()
        .map(|stop| {
            let mut fields = Fields::default();
            fields.add("offset", stop.offset);
            fields.add("stopColor", color_text(stop.color));
            fields.add_number("stopOpacity", stop.opacity, 1.0);
            fields.text()
        })
        .collect();
    fields.add("stops", format!("{{ {} }}", stops.join(", ")));
    match spread {
        Spread::Pad => {}
        Spread::Reflect => fields.add("spreadMethod", "\"reflect\""),
        Spread::Repeat => fields.add("spreadMethod", "\"repeat\""),
    }
    if *linear {
        fields.add("colorInterpolation", "\"linearRGB\"");
    }
    fields.add_transform("gradientTransform", transform);
    fields.text()
}

fn size_text([across, down]: Size) -> String {
    if across == down {
        across.to_string()
    } else {
        format!("Vector2.new({across}, {down})")
    }
}

fn color_text(color: Color) -> String {
    match color {
        Color::Current => "\"currentColor\"".to_owned(),
        Color::Rgb([r, g, b]) => format!("Color3.fromHex(\"{r:02X}{g:02X}{b:02X}\")"),
    }
}

fn list(numbers: &[f64]) -> String {
    let numbers: Vec<String> = numbers.iter().map(f64::to_string).collect();
    format!("{{ {} }}", numbers.join(", "))
}

/// A name as the key of a table in Luau.
fn key(name: &str) -> String {
    if is_word(name) {
        name.to_owned()
    } else {
        format!("[{}]", quoted(name))
    }
}

const KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local",
    "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

/// Whether Luau takes it as a name without quotes.
pub(crate) fn is_word(name: &str) -> bool {
    !name.starts_with(|first: char| first.is_ascii_digit())
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
        && !name.is_empty()
        && !KEYWORDS.contains(&name)
}

/// Text in quotes, which Luau and TypeScript read alike.
pub(crate) fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' | '\\' => quoted.extend(['\\', letter]),
            letter if letter.is_control() => {
                quoted += &format!("\\u{{{:x}}}", u32::from(letter));
            }
            letter => quoted.push(letter),
        }
    }
    quoted.push('"');
    quoted
}
