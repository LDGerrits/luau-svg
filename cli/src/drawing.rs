//! The Rust twin of `runtime/src/types.luau`, where each field is explained. What has a default there is never absent here.

/// `a b c d e f`, as in an SVG.
pub type Transform = [f64; 6];

/// How much it is across and down.
pub type Size = [f64; 2];

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub width: f64,
    pub height: f64,
    pub shapes: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
#[expect(clippy::large_enum_variant, reason = "nearly all are shapes")]
pub enum Node {
    Shape(Shape),
    Group(Group),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub path: String,
    pub fill: Option<Paint>,
    pub even_odd: bool,
    pub stroke: Option<Stroke>,
    pub opacity: f64,
    pub crisp: bool,
    pub transform: Option<Transform>,
    pub id: Option<String>,
}

impl Shape {
    pub fn paints(&self) -> impl Iterator<Item = &Paint> {
        let line = self.stroke.as_ref().map(|stroke| &stroke.paint);
        self.fill.iter().chain(line)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub paint: Paint,
    pub width: f64,
    pub cap: Cap,
    pub join: Join,
    pub miter_limit: f64,
    pub dashes: Vec<f64>,
    pub dash_offset: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Join {
    Miter,
    Round,
    Bevel,
}

/// Its shapes have the transforms of the groups it was in. So it has one only when
/// what's done to it goes askew, or when it's a moved copy.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub shapes: Vec<Node>,
    pub shadows: Vec<Shadow>,
    pub shadow_only: bool,
    pub spread: Size,
    pub blur: Size,
    pub linear: bool,
    pub opacity: f64,
    pub mask: Option<Mask>,
    pub transform: Option<Transform>,
}

impl Group {
    pub fn of(shapes: Vec<Node>) -> Group {
        Group {
            shapes,
            shadows: Vec::new(),
            shadow_only: false,
            spread: [0.0; 2],
            blur: [0.0; 2],
            linear: false,
            opacity: 1.0,
            mask: None,
            transform: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shadow {
    pub color: Color,
    pub opacity: f64,
    pub x: f64,
    pub y: f64,
    pub spread: Size,
    pub blur: Size,
    pub inner: bool,
    pub solid: bool,
    pub knockout: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub shapes: Vec<Node>,
    pub kind: MaskType,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MaskType {
    Alpha,
    Luminance,
    LinearLuminance,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Color(Color),
    Linear(LinearGradient),
    Radial(RadialGradient),
}

impl Paint {
    /// Those of a gradient.
    pub fn stops(&self) -> &[Stop] {
        match self {
            Paint::Color(_) => &[],
            Paint::Linear(gradient) => &gradient.stops,
            Paint::Radial(gradient) => &gradient.stops,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Color {
    Rgb([u8; 3]),
    /// `currentColor`
    Current,
}

/// It has no transform, as two other ends can say the same.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub stops: Vec<Stop>,
    pub spread: Spread,
    pub linear: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RadialGradient {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub fx: f64,
    pub fy: f64,
    pub fr: f64,
    pub stops: Vec<Stop>,
    pub spread: Spread,
    pub linear: bool,
    pub transform: Option<Transform>,
}

/// Two stops at the same offset are a hard edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub offset: f64,
    pub color: Color,
    pub opacity: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spread {
    Pad,
    Reflect,
    Repeat,
}

impl Drawing {
    /// Makes `currentColor` of a colour. Not in a mask, where a colour says how much shows, and not of a shadow.
    pub fn make_current(&mut self, color: [u8; 3]) {
        fn change(now: &mut Color, color: [u8; 3]) {
            if *now == Color::Rgb(color) {
                *now = Color::Current;
            }
        }
        fn change_paint(paint: &mut Paint, color: [u8; 3]) {
            let stops = match paint {
                Paint::Color(now) => return change(now, color),
                Paint::Linear(gradient) => &mut gradient.stops,
                Paint::Radial(gradient) => &mut gradient.stops,
            };
            for stop in stops {
                change(&mut stop.color, color);
            }
        }
        fn change_all(nodes: &mut [Node], color: [u8; 3]) {
            for node in nodes {
                match node {
                    Node::Group(group) => change_all(&mut group.shapes, color),
                    Node::Shape(shape) => {
                        let stroke = shape.stroke.as_mut().map(|stroke| &mut stroke.paint);
                        for paint in shape.fill.as_mut().into_iter().chain(stroke) {
                            change_paint(paint, color);
                        }
                    }
                }
            }
        }
        change_all(&mut self.shapes, color);
    }

    /// How many groups are in one another at most.
    pub(crate) fn depth(&self) -> usize {
        fn of(nodes: &[Node]) -> usize {
            let deep = nodes.iter().map(|node| match node {
                Node::Shape(_) => 0,
                Node::Group(group) => {
                    let mask = group.mask.as_ref().map_or(0, |mask| of(&mask.shapes));
                    1 + of(&group.shapes).max(mask)
                }
            });
            deep.max().unwrap_or(0)
        }
        of(&self.shapes)
    }

    /// The ids that `colors` can name, in the order in which they're drawn. Those in a mask aren't there, as it has no
    /// colours to change, and those of which only the shadow shows neither.
    pub fn ids(&self) -> Vec<&str> {
        fn collect<'a>(nodes: &'a [Node], ids: &mut Vec<&'a str>) {
            for node in nodes {
                match node {
                    Node::Group(group) if group.shadow_only => {}
                    Node::Group(group) => collect(&group.shapes, ids),
                    Node::Shape(shape) => {
                        if let Some(id) = shape.id.as_deref()
                            && !ids.contains(&id)
                        {
                            ids.push(id);
                        }
                    }
                }
            }
        }
        let mut ids = Vec::new();
        collect(&self.shapes, &mut ids);
        ids
    }
}
