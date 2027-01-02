use usvg::filtra_types::{ColorInterpolation as ColorInterpolationFilters, Primitive};
use usvg::{ColorInterpolation, PaintOrder};

use crate::drawing::*;
use crate::effects::{self, Filtered};
use crate::geometry::{Area, Matrix, decimals_for, has_inside, path_data, rectangle, rounded};
use crate::turning::turned;

const WHITE: Color = Color::Rgb([255; 3]);
const OPACITY_DECIMALS: i32 = 3;
const OFFSET_DECIMALS: i32 = 4;
const MATRIX_DIGITS: i32 = 6;

pub struct Converted {
    pub drawing: Drawing,
    pub problems: Vec<String>,
}

pub fn convert(
    tree: &usvg::Tree,
    recolored: Option<&usvg::Tree>,
    filters: Option<&[String]>,
) -> Converted {
    let Some(recolored) = recolored else {
        return converted(tree, &[], filters).0;
    };
    let (_, others) = converted(recolored, &[], filters);
    let (mut all, colors) = converted(tree, &others, filters);
    if all.problems.is_empty() && colors.len() != others.len() {
        all.problems
            .push("it can't be told which of its colours are currentColor".to_owned());
    }
    all
}

fn converted(
    tree: &usvg::Tree,
    second_colors: &[usvg::Color],
    filters: Option<&[String]>,
) -> (Converted, Vec<usvg::Color>) {
    let (width, height) = (
        shortest(tree.size().width()),
        shortest(tree.size().height()),
    );
    let mut converter = Converter {
        second_colors,
        filters,
        size: width.max(height),
        view: Area {
            left: 0.0,
            top: 0.0,
            right: width,
            bottom: height,
        },
        problems: Vec::new(),
        colors: Vec::new(),
    };
    let shapes = converter.nodes(tree.root(), Matrix::SAME, "");
    let drawing = Drawing {
        width,
        height,
        shapes,
    };
    let problems = converter.problems;
    (Converted { drawing, problems }, converter.colors)
}

fn shortest(number: f32) -> f64 {
    number.to_string().parse().unwrap_or(number.into())
}

struct Converter<'a> {
    second_colors: &'a [usvg::Color],
    filters: Option<&'a [String]>,
    size: f64,
    view: Area,
    problems: Vec<String>,
    colors: Vec<usvg::Color>,
}

type Painted = (Paint, f64);

impl Converter<'_> {
    fn nodes(&mut self, group: &usvg::Group, matrix: Matrix, id: &str) -> Vec<Node> {
        let mut nodes = Vec::new();
        for child in group.children() {
            match child {
                usvg::Node::Group(group) => nodes.extend(self.group(group, matrix, id)),
                usvg::Node::Path(path) => nodes.extend(self.path(path, matrix, id)),
                usvg::Node::Text(text) => {
                    let mut text = self.group(text.flattened(), matrix, id);
                    // No browser gives letters hard edges, whatever `text-rendering` says.
                    each_shape(&mut text, &mut |shape| shape.crisp = false);
                    nodes.extend(text);
                }
                usvg::Node::Image(_) => self.stop("it has an image in it, which can't be drawn"),
            }
        }
        nodes
    }

    fn group(&mut self, group: &usvg::Group, matrix: Matrix, id: &str) -> Vec<Node> {
        if group.opacity().get() == 0.0 {
            return Vec::new();
        }
        if group.blend_mode() != usvg::BlendMode::Normal {
            self.stop("blending (mix-blend-mode) can't be drawn");
        }
        let matrix = matrix.after(group.transform());
        let id = if group.id().is_empty() {
            id
        } else {
            group.id()
        };
        let mut nodes = self.filtered(group, matrix, id);
        if group.clip_path().is_some() || group.mask().is_some() {
            let Some(seen) = self.seen(group, matrix) else {
                return Vec::new();
            };
            if let Some(clip) = group.clip_path() {
                nodes = self.clipped(nodes, clip, matrix, seen);
            }
            if let Some(mask) = group.mask() {
                nodes = self.masked(nodes, mask, matrix, seen);
            }
        }
        faded(nodes, group.opacity().get().into())
    }

    fn filtered(&mut self, group: &usvg::Group, matrix: Matrix, id: &str) -> Vec<Node> {
        if (group.filters().iter()).any(|filter| effects::is_askew(filter, matrix)) {
            return self.turned(group, matrix, id);
        }
        let mut all = Filtered {
            nodes: self.nodes(group, matrix, id),
            area: self.content(group).unwrap_or(Area::NONE),
        };
        for filter in group.filters() {
            all = self.through(all, filter, group, matrix);
        }
        all.nodes
    }

    fn turned(&mut self, group: &usvg::Group, matrix: Matrix, id: &str) -> Vec<Node> {
        let scale = matrix.most_stretch();
        let upright = Matrix([scale, 0.0, 0.0, scale, 0.0, 0.0]);
        let Some(turn) = upright.inverse().map(|back| matrix.after(back)) else {
            return Vec::new();
        };
        let Some(back) = turn.inverse() else {
            return Vec::new();
        };
        let view = self.view;
        self.view = view.through(back);
        let nodes = self.filtered(group, upright, id);
        self.view = view;
        if nodes.is_empty() {
            return nodes;
        }
        vec![Node::Group(Group {
            transform: Some(short(turn, self.size)),
            ..Group::of(nodes)
        })]
    }

    fn through(
        &mut self,
        all: Filtered,
        filter: &usvg::filter::Filter,
        group: &usvg::Group,
        matrix: Matrix,
    ) -> Filtered {
        let nothing = Filtered {
            nodes: Vec::new(),
            area: Area::NONE,
        };
        let Some(back) = matrix.inverse() else {
            return nothing;
        };
        let is_empty = all.area == Area::NONE;
        let region = (!self.is_function(filter, group)).then(|| filter.region.into());
        let place = effects::Place {
            matrix,
            size: self.size,
            region,
            edge: self.rectangle(filter.rect().to_rect(), matrix),
            shapes: count(group),
        };
        let mut color =
            |[red, green, blue]: [u8; 3]| self.color(usvg::Color::new_rgb(red, green, blue));
        match effects::filtered(all, filter, &place, &mut color) {
            Ok(_) if is_empty => nothing,
            Ok(all) => {
                let seen = all.area.intersection(self.view.through(back));
                match region {
                    Some(region) if !region.covers(seen, self.slack(matrix)) => Filtered {
                        nodes: masked(all.nodes, vec![place.edge], MaskType::Alpha),
                        area: all.area.intersection(region),
                    },
                    _ => all,
                }
            }
            Err(what) => {
                self.stop(&format!(
                    "a filter can only blur, cast shadows and change colours, and this one has {what}"
                ));
                nothing
            }
        }
    }

    /// Whether usvg made it from a filter function, such as `blur(2px)`. Those have no region, and usvg gives them one.
    fn is_function(&self, filter: &usvg::filter::Filter, group: &usvg::Group) -> bool {
        let is_new = (self.filters).is_some_and(|ids| ids.iter().all(|id| id != filter.id()));
        let wider = match filter.nodes() {
            [step] if step.color_interpolation == ColorInterpolationFilters::Srgb => {
                match step.primitive {
                    Primitive::GaussianBlur(_) | Primitive::DropShadow(_) => 2.0,
                    _ => 1.2,
                }
            }
            _ => return false,
        };
        is_new
            && group.bounding_box().is_some_and(|own| {
                let expected = own.width() * wider;
                (filter.region.width - expected).abs() <= expected * 1e-4
            })
    }

    fn reach(&self, group: &usvg::Group) -> Option<Area> {
        group
            .filters()
            .iter()
            .fold(self.content(group), |area, filter| {
                if self.is_function(filter, group) {
                    area.map(|area| effects::reach(filter, area))
                } else {
                    Some(filter.region.into())
                }
            })
    }

    fn content(&self, group: &usvg::Group) -> Option<Area> {
        let areas = group.children().iter().filter_map(|child| match child {
            usvg::Node::Group(group) => {
                let mut area = self.reach(group)?;
                if let Some(clip) = group.clip_path()
                    && group.filters().is_empty()
                {
                    let own = Area::from(clip.root().stroke_bounding_box()?);
                    area = area.intersection(own.through(clip.transform().into()));
                }
                let is_there = area.left <= area.right && area.top <= area.bottom;
                is_there.then(|| area.through(group.transform().into()))
            }
            other => other.stroke_bounding_box().map(Area::from),
        });
        areas.reduce(Area::union)
    }

    fn rectangle(&self, rect: usvg::Rect, matrix: Matrix) -> Node {
        let path = usvg::tiny_skia_path::PathBuilder::from_rect(rect);
        Node::Shape(Shape {
            path: path_data(&path, matrix, decimals_for(self.size)),
            fill: Some(Paint::Color(WHITE)),
            even_odd: false,
            stroke: None,
            opacity: 1.0,
            crisp: false,
            transform: None,
            id: None,
        })
    }

    fn seen(&self, group: &usvg::Group, matrix: Matrix) -> Option<Area> {
        let all = self.reach(group)?;
        Some(all.intersection(self.view.through(matrix.inverse()?)))
    }

    fn slack(&self, matrix: Matrix) -> f64 {
        self.size / 10_000.0 / matrix.most_stretch()
    }

    fn clipped(
        &mut self,
        nodes: Vec<Node>,
        clip: &usvg::ClipPath,
        matrix: Matrix,
        seen: Area,
    ) -> Vec<Node> {
        let nodes = match clip.clip_path() {
            Some(further) => self.clipped(nodes, further, matrix, seen),
            None => nodes,
        };
        let cuts = only_rectangle(clip.root(), clip.transform().into())
            .is_none_or(|area| !area.covers(seen, self.slack(matrix)));
        if !cuts {
            return nodes;
        }
        let mut shapes = self.nodes(clip.root(), matrix.after(clip.transform()), "");
        each_shape(&mut shapes, &mut |shape| {
            shape.fill = Some(Paint::Color(WHITE));
            // A browser cuts smoothly, whatever `shape-rendering` says.
            shape.crisp = false;
            shape.id = None;
        });
        masked(nodes, shapes, MaskType::Alpha)
    }

    fn masked(
        &mut self,
        nodes: Vec<Node>,
        mask: &usvg::Mask,
        matrix: Matrix,
        seen: Area,
    ) -> Vec<Node> {
        let nodes = match mask.mask() {
            Some(further) => self.masked(nodes, further, matrix, seen),
            None => nodes,
        };
        let mut shapes = self.nodes(mask.root(), matrix, "");
        each_shape(&mut shapes, &mut |shape| shape.id = None);

        let kind = match mask.kind() {
            usvg::MaskType::Alpha => MaskType::Alpha,
            usvg::MaskType::Luminance if all(&shapes, &is_white) => MaskType::Alpha,
            usvg::MaskType::Luminance
                if mask.color_interpolation() == ColorInterpolation::LinearRGB =>
            {
                MaskType::LinearLuminance
            }
            usvg::MaskType::Luminance => MaskType::Luminance,
        };

        let rect = Area::from(mask.rect().to_rect());
        if self
            .content(mask.root())
            .is_some_and(|content| !rect.covers(content.intersection(seen), self.slack(matrix)))
        {
            let edge = self.rectangle(mask.rect().to_rect(), matrix);
            shapes = masked(shapes, vec![edge], MaskType::Alpha);
        }
        masked(nodes, shapes, kind)
    }

    fn path(&mut self, path: &usvg::Path, matrix: Matrix, id: &str) -> Vec<Node> {
        if !path.is_visible() {
            return Vec::new();
        }
        let id = if path.id().is_empty() { id } else { path.id() };
        let stretched =
            (path.stroke().is_some() && matrix.even_scale().is_none()).then_some(matrix);
        let is_line_first = path.paint_order() == PaintOrder::StrokeAndFill;
        let is_one = !is_line_first
            && path.fill().is_some_and(|fill| fill.opacity().get() == 1.0)
            && path
                .stroke()
                .is_some_and(|stroke| stroke.opacity().get() == 1.0);

        let filled = path
            .fill()
            .filter(|_| has_inside(path.data()))
            .and_then(|fill| {
                let place = Place::new(matrix, stretched.filter(|_| is_one), self.size);
                let (paint, opacity) = self.paint(fill.paint(), place.matrix, place.size)?;
                let opacity = rounded(opacity * f64::from(fill.opacity().get()), OPACITY_DECIMALS);
                let is_even_odd = fill.rule() == usvg::FillRule::EvenOdd;
                let dashes = path.stroke().and_then(usvg::Stroke::dasharray);
                let turned = (!is_one || dashes.is_none())
                    .then(|| turned(path.data(), is_even_odd, is_one))
                    .flatten();
                (opacity > 0.0).then(|| Shape {
                    fill: Some(paint),
                    even_odd: is_even_odd && turned.is_none(),
                    opacity,
                    ..place.shape(turned.as_ref().unwrap_or(path.data()), id)
                })
            });
        let lined = path.stroke().and_then(|stroke| {
            let place = Place::new(matrix, stretched, self.size);
            let (paint, opacity) = self.paint(stroke.paint(), place.matrix, place.size)?;
            let opacity = rounded(
                opacity * f64::from(stroke.opacity().get()),
                OPACITY_DECIMALS,
            );
            (opacity > 0.0).then(|| Shape {
                stroke: Some(stroke_of(stroke, paint, &place)),
                opacity,
                ..place.shape(path.data(), id)
            })
        });

        let shapes = match (filled, lined) {
            (Some(fill), Some(line)) if is_line_first => vec![line, fill],
            (Some(fill), Some(line)) if fill.opacity == 1.0 && line.opacity == 1.0 => vec![Shape {
                stroke: line.stroke,
                ..fill
            }],
            (fill, line) => fill.into_iter().chain(line).collect(),
        };
        let crisp = !path.rendering_mode().use_shape_antialiasing();
        let shapes = shapes.into_iter().map(|shape| Shape { crisp, ..shape });
        shapes.map(Node::Shape).collect()
    }

    fn paint(&mut self, paint: &usvg::Paint, matrix: Matrix, size: f64) -> Option<Painted> {
        match paint {
            usvg::Paint::Color(color) => Some((Paint::Color(self.color(*color)), 1.0)),
            usvg::Paint::LinearGradient(gradient) => {
                let (stops, linear) = self.stops(gradient);
                let matrix = matrix.after(gradient.transform());
                let [x1, y1, x2, y2] =
                    [gradient.x1(), gradient.y1(), gradient.x2(), gradient.y2()].map(f64::from);
                let (x, y) = (x2 - x1, y2 - y1);
                let length = x * x + y * y;
                let determinant = matrix.determinant();
                if length == 0.0 || determinant == 0.0 {
                    return only_last(&stops);
                }
                let [a, b, c, d, ..] = matrix.0;
                let (x, y) = ((d * x - b * y) / determinant, (a * y - c * x) / determinant);
                let back = length / (x * x + y * y);
                let (x1, y1) = matrix.at(x1, y1);
                let [x1, y1, x2, y2] = [x1, y1, x1 + x * back, y1 + y * back]
                    .map(|number| rounded(number, decimals_for(size) + 1));
                if (x1, y1) == (x2, y2) {
                    return only_last(&stops);
                }
                let spread = spread_of(gradient);
                Some((
                    Paint::Linear(LinearGradient {
                        x1,
                        y1,
                        x2,
                        y2,
                        stops,
                        spread,
                        linear,
                    }),
                    1.0,
                ))
            }
            usvg::Paint::RadialGradient(gradient) => {
                let (stops, linear) = self.stops(gradient);
                let matrix = matrix.after(gradient.transform());
                if matrix.determinant() == 0.0 {
                    return only_last(&stops);
                }
                let even = matrix.even_scale();
                let (inner, scale, decimals) = match even {
                    Some(scale) => (matrix, scale, decimals_for(size) + 1),
                    None => (
                        Matrix::SAME,
                        1.0,
                        decimals_for(size / matrix.most_stretch()) + 1,
                    ),
                };
                let place = |x: f32, y: f32| {
                    let (x, y) = inner.at(x.into(), y.into());
                    (rounded(x, decimals), rounded(y, decimals))
                };
                let length = |number: f32| rounded(f64::from(number) * scale, decimals);
                let r = length(gradient.r().get());
                if r == 0.0 {
                    return only_last(&stops);
                }
                let (cx, cy) = place(gradient.cx(), gradient.cy());
                let (fx, fy) = place(gradient.fx(), gradient.fy());
                Some((
                    Paint::Radial(RadialGradient {
                        cx,
                        cy,
                        r,
                        fx,
                        fy,
                        fr: length(gradient.fr().get()),
                        stops,
                        spread: spread_of(gradient),
                        linear,
                        transform: even.is_none().then(|| short(matrix, size)),
                    }),
                    1.0,
                ))
            }
            usvg::Paint::Pattern(_) => {
                self.stop("a pattern can't be drawn");
                None
            }
        }
    }

    fn stops(&mut self, gradient: &usvg::BaseGradient) -> (Vec<Stop>, bool) {
        let stops: Vec<Stop> = gradient
            .stops()
            .iter()
            .map(|stop| Stop {
                offset: rounded(stop.offset().get().into(), OFFSET_DECIMALS),
                color: self.color(stop.color()),
                opacity: rounded(stop.opacity().get().into(), OPACITY_DECIMALS),
            })
            .collect();
        let is_linear = gradient.color_interpolation() == ColorInterpolation::LinearRGB
            && stops.iter().any(|stop| stop.color != stops[0].color);
        (stops, is_linear)
    }

    fn color(&mut self, color: usvg::Color) -> Color {
        let other = self.second_colors.get(self.colors.len());
        self.colors.push(color);
        match other {
            Some(other) if *other != color => Color::Current,
            _ => Color::Rgb([color.red, color.green, color.blue]),
        }
    }

    fn stop(&mut self, problem: &str) {
        self.problems.push(problem.to_owned());
    }
}

struct Place {
    matrix: Matrix,
    transform: Option<Transform>,
    size: f64,
}

impl Place {
    fn new(matrix: Matrix, own: Option<Matrix>, size: f64) -> Place {
        match own {
            Some(own) => Place {
                matrix: Matrix::SAME,
                transform: Some(short(own, size)),
                size: size / own.most_stretch(),
            },
            None => Place {
                matrix,
                transform: None,
                size,
            },
        }
    }

    fn shape(&self, data: &usvg::tiny_skia_path::Path, id: &str) -> Shape {
        Shape {
            path: path_data(data, self.matrix, decimals_for(self.size)),
            fill: None,
            even_odd: false,
            stroke: None,
            opacity: 1.0,
            crisp: false,
            transform: self.transform,
            id: (!id.is_empty()).then(|| id.to_owned()),
        }
    }
}

fn stroke_of(stroke: &usvg::Stroke, paint: Paint, place: &Place) -> Stroke {
    let scale = place.matrix.even_scale().unwrap_or(1.0);
    let length = |number: f32| rounded(f64::from(number) * scale, decimals_for(place.size) + 1);
    Stroke {
        paint,
        width: length(stroke.width().get()),
        cap: match stroke.linecap() {
            usvg::LineCap::Butt => Cap::Butt,
            usvg::LineCap::Round => Cap::Round,
            usvg::LineCap::Square => Cap::Square,
        },
        join: match stroke.linejoin() {
            usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => Join::Miter,
            usvg::LineJoin::Round => Join::Round,
            usvg::LineJoin::Bevel => Join::Bevel,
        },
        miter_limit: rounded(stroke.miterlimit().get().into(), 3),
        dashes: (stroke.dasharray().unwrap_or_default().iter())
            .map(|dash| length(*dash))
            .collect(),
        dash_offset: length(stroke.dashoffset()),
    }
}

/// What a gradient without any length paints.
fn only_last(stops: &[Stop]) -> Option<Painted> {
    let last = stops.last()?;
    Some((Paint::Color(last.color), last.opacity))
}

fn spread_of(gradient: &usvg::BaseGradient) -> Spread {
    match gradient.spread_method() {
        usvg::SpreadMethod::Pad => Spread::Pad,
        usvg::SpreadMethod::Reflect => Spread::Reflect,
        usvg::SpreadMethod::Repeat => Spread::Repeat,
    }
}

fn short(matrix: Matrix, size: f64) -> Transform {
    let most = matrix.0[..4]
        .iter()
        .fold(0f64, |most, number| most.max(number.abs()));
    let digits = MATRIX_DIGITS - most.log10().ceil() as i32;
    let mut numbers = matrix.0.map(|number| rounded(number, digits));
    for index in [4, 5] {
        numbers[index] = rounded(matrix.0[index], decimals_for(size) + 1);
    }
    numbers
}

fn count(group: &usvg::Group) -> usize {
    let counts = group.children().iter().map(|child| match child {
        usvg::Node::Group(group) => count(group),
        usvg::Node::Text(text) => count(text.flattened()),
        _ => 1,
    });
    counts.sum()
}

fn only_rectangle(group: &usvg::Group, matrix: Matrix) -> Option<Area> {
    let [child] = group.children() else {
        return None;
    };
    match child {
        usvg::Node::Path(path) => rectangle(path.data(), matrix),
        usvg::Node::Group(group) if group.clip_path().is_none() => {
            only_rectangle(group, matrix.after(group.transform()))
        }
        _ => None,
    }
}

pub(crate) fn masked(mut nodes: Vec<Node>, shapes: Vec<Node>, kind: MaskType) -> Vec<Node> {
    if nodes.is_empty() || shapes.is_empty() {
        return Vec::new();
    }
    let mask = Some(Mask { shapes, kind });
    if let [Node::Group(group)] = nodes.as_mut_slice()
        && group.mask.is_none()
        && group.transform.is_none()
    {
        group.mask = mask;
        return nodes;
    }
    vec![Node::Group(Group {
        mask,
        ..Group::of(nodes)
    })]
}

fn faded(mut nodes: Vec<Node>, opacity: f64) -> Vec<Node> {
    if opacity == 1.0 || nodes.is_empty() {
        return nodes;
    }
    match nodes.as_mut_slice() {
        [Node::Group(group)] => group.opacity = rounded(group.opacity * opacity, OPACITY_DECIMALS),
        [Node::Shape(shape)] if shape.fill.is_none() || shape.stroke.is_none() => {
            shape.opacity = rounded(shape.opacity * opacity, OPACITY_DECIMALS);
        }
        _ => {
            return vec![Node::Group(Group {
                opacity: rounded(opacity, OPACITY_DECIMALS),
                ..Group::of(nodes)
            })];
        }
    }
    nodes
}

fn each_shape(nodes: &mut [Node], change: &mut impl FnMut(&mut Shape)) {
    for node in nodes {
        match node {
            Node::Shape(shape) => change(shape),
            Node::Group(group) => each_shape(&mut group.shapes, change),
        }
    }
}

fn all(nodes: &[Node], is: &impl Fn(&Shape) -> bool) -> bool {
    nodes.iter().all(|node| match node {
        Node::Shape(shape) => is(shape),
        Node::Group(group) => {
            group.shadows.is_empty() && group.blur == [0.0; 2] && all(&group.shapes, is)
        }
    })
}

fn is_white(shape: &Shape) -> bool {
    shape.paints().all(|paint| match paint {
        Paint::Color(color) => *color == WHITE,
        Paint::Linear(LinearGradient { stops, .. })
        | Paint::Radial(RadialGradient { stops, .. }) => {
            stops.iter().all(|stop| stop.color == WHITE)
        }
    })
}
