//! Works out which blurs, shadows and other colours a filter comes down to. Hardly any file has a filter for something
//! else, but a shadow alone takes up to seven steps, and each tool writes others.

use usvg::filtra_types::{
    BlendMode, Color as Flood, ColorInterpolation, CompositeOperator, Filter, Input,
    MorphologyOperator, Node as Step, Primitive, Rect,
};

use crate::change::{self, Change};
use crate::convert::behind;
use crate::drawing::*;
use crate::geometry::{Area, Matrix, decimals_for, rounded};

const BLACK: Color = Color::Rgb([0; 3]);
const NONE: Size = [0.0; 2];
/// A matrix that makes alpha so much higher is there to make everything opaque. Figma has 127.
const SOLID: f32 = 100.0;
/// How many standard deviations past an edge a blur can still be seen. Figma cuts it off there too.
const SEEN: f64 = 2.0;
/// And where there's nothing left of it.
const FULLY: f64 = 3.0;
const OPACITY_DECIMALS: i32 = 3;
/// What may stick out of the region of a filter when that's cut off before the next step, as a part of the picture. Many
/// regions are a little too small, and nobody sees what that does.
const LOST: f64 = 0.02;
/// The same for a shadow that the shapes are cut out of, or that's inside them. That has to be one thing, so beyond this
/// it's refused.
const LOST_OF_SHADOW: f64 = 0.125;
/// A glow has what it's for twice, and a glow of a glow four times.
const MOST_COPIES: usize = 32;

/// What the filter is for.
pub struct Place {
    /// Where it's drawn, which isn't askew for it.
    pub matrix: Matrix,
    /// How large the whole picture is.
    pub size: f64,
    /// What the filter cuts off. A filter function of CSS cuts nothing.
    pub region: Option<Area>,
    /// The same, in the drawing.
    pub edge: Node,
    /// How many shapes there are in what's filtered.
    pub shapes: usize,
}

#[derive(Clone)]
pub struct Filtered {
    pub nodes: Vec<Node>,
    /// How far what it draws goes, as far as anyone can see.
    pub area: Area,
}

/// Whether what it does goes straight across and down where it's made, but not where that ends up.
pub fn is_askew<I>(filter: &Filter<I>, matrix: Matrix) -> bool {
    let is_even = matrix.even_scale().is_some();
    let turns = |x: f32, y: f32| (x > 0.0 || y > 0.0) && !(is_even && x == y);
    !matrix.is_upright()
        && filter.nodes().iter().any(|step| match &step.primitive {
            Primitive::GaussianBlur(blur) => turns(blur.std_dev_x, blur.std_dev_y),
            Primitive::DropShadow(shadow) => turns(shadow.std_dev_x, shadow.std_dev_y),
            Primitive::Morphology(spread) => spread.radius_x > 0.0 || spread.radius_y > 0.0,
            _ => false,
        })
}

/// How far a filter function goes, past something this large.
pub fn reach<I>(filter: &Filter<I>, area: Area) -> Area {
    filter
        .nodes()
        .iter()
        .fold(area, |area, step| match &step.primitive {
            Primitive::GaussianBlur(blur) => {
                area.grown(size_of(blur.std_dev_x, blur.std_dev_y).map(|side| FULLY * side))
            }
            Primitive::DropShadow(shadow) => {
                let soft = size_of(shadow.std_dev_x, shadow.std_dev_y).map(|side| FULLY * side);
                let moved = area.moved(shadow.dx.into(), shadow.dy.into());
                area.and(moved.grown(soft))
            }
            _ => area,
        })
}

/// What `all` is with a filter over it. `color` says what a colour is in a drawing.
pub fn filtered<I>(
    all: Filtered,
    filter: &Filter<I>,
    place: &Place,
    color: &mut dyn FnMut([u8; 3]) -> Color,
) -> Result<Filtered, String> {
    let mut reader = Reader {
        sources: vec![all],
        lost: if filter.nodes().iter().any(cuts) {
            LOST_OF_SHADOW
        } else {
            LOST
        },
        place,
        color,
    };
    // A browser cuts what each step makes to the region. Chrome doesn't for what's filtered, when a step takes that as it is.
    let goes_on = |step: &Step<I>| {
        goes_further(&step.primitive)
            && (step.inputs.iter()).any(|input| matches!(input, Input::Result(_)))
    };
    if filter.nodes().iter().any(goes_on) {
        reader.sources = vec![reader.within(reader.sources[0].clone(), LOST)];
    }
    let mut results: Vec<Value> = Vec::new();
    for step in filter.nodes() {
        let mut inputs = Vec::new();
        for input in &step.inputs {
            inputs.push(match input {
                Input::SourceGraphic => Value::Picture(Copy::of(0).into()),
                Input::SourceAlpha => Value::Picture(
                    Copy {
                        color: Some(BLACK),
                        ..Copy::of(0)
                    }
                    .into(),
                ),
                Input::Result(index) => match results[*index].clone() {
                    Value::Picture(picture) if goes_further(&step.primitive) => {
                        Value::Picture(reader.ended(picture)?)
                    }
                    result => result,
                },
            });
        }
        results.push(reader.step(step, inputs)?);
    }
    let picture = match results.pop() {
        Some(Value::Picture(picture)) => picture,
        Some(Value::Fill(..)) => return Err(FILLS.to_owned()),
        None => Picture::default(),
    };
    let built = reader.build(picture)?;
    let Some(region) = place.region else {
        return Ok(built);
    };
    let shown = built.area.both(region);
    if (filter.subregions().into_iter()).any(|part| !Area::from(part).covers(shown, 1e-3)) {
        return Err("a step with an `x`, `y`, `width` or `height` of its own".to_owned());
    }
    Ok(built)
}

const FILLS: &str = "a <feFlood> that isn't cut to the shapes";

/// What a step makes.
#[derive(Clone)]
enum Value {
    Fill(Color, f64),
    Picture(Picture),
}

#[derive(Clone, Default)]
struct Picture {
    /// From the bottom up.
    copies: Vec<Copy>,
    /// Whether they lie over one another in linear RGB. Nothing when that looks the same.
    linear: Option<bool>,
}

impl From<Copy> for Picture {
    fn from(copy: Copy) -> Self {
        Picture {
            copies: vec![copy],
            linear: None,
        }
    }
}

/// One of the sources again, with what was done to it.
#[derive(Clone, Debug, PartialEq)]
struct Copy {
    of: usize,
    /// It has its own colours without one.
    color: Option<Color>,
    opacity: f64,
    x: f64,
    y: f64,
    spread: Size,
    /// After it was spread.
    blur: Size,
    /// Whether that was in linear RGB. Nothing when it looks the same.
    linear: Option<bool>,
    solid: bool,
    inner: bool,
    knockout: bool,
}

impl Copy {
    fn of(source: usize) -> Copy {
        Copy {
            of: source,
            color: None,
            opacity: 1.0,
            x: 0.0,
            y: 0.0,
            spread: NONE,
            blur: NONE,
            linear: None,
            solid: false,
            inner: false,
            knockout: false,
        }
    }

    /// Whether it still covers what its source does, whatever colour it has.
    fn is_in_place(&self) -> bool {
        let bare = Copy {
            color: self.color,
            solid: self.solid,
            ..Copy::of(self.of)
        };
        *self == bare
    }

    /// Whether all it has of each pixel can still be made opaque.
    fn is_sharp(&self) -> bool {
        self.blur == NONE && self.opacity == 1.0 && !self.is_cut()
    }

    fn is_cut(&self) -> bool {
        self.inner || self.knockout
    }
}

struct Reader<'a> {
    /// What's filtered, and what a step made of it that another goes on with as a whole.
    sources: Vec<Filtered>,
    /// Of what's moved on.
    lost: f64,
    place: &'a Place,
    color: &'a mut dyn FnMut([u8; 3]) -> Color,
}

impl Reader<'_> {
    fn step<I>(&mut self, step: &Step<I>, inputs: Vec<Value>) -> Result<Value, String> {
        let is_linear = step.color_interpolation == ColorInterpolation::LinearRgb;
        if let Primitive::Flood(flood) = &step.primitive {
            let opacity = f64::from(flood.color.a * flood.opacity);
            let color = self.flood(flood.color);
            return Ok(if opacity == 0.0 {
                Value::Picture(Picture::default())
            } else {
                Value::Fill(color, opacity)
            });
        }
        if let (
            Primitive::Composite(composite),
            [Value::Fill(color, opacity), Value::Picture(shape)],
        ) = (&step.primitive, inputs.as_slice())
            && composite.operator == CompositeOperator::In
        {
            return Ok(Value::Picture(match self.one(shape.clone())? {
                Some(copy) => Copy {
                    color: Some(*color),
                    opacity: copy.opacity * opacity,
                    linear: None,
                    ..copy
                }
                .into(),
                None => Picture::default(),
            }));
        }
        let inputs = inputs.into_iter().map(|input| match input {
            Value::Picture(picture) => Ok(picture),
            Value::Fill(..) => Err(FILLS.to_owned()),
        });
        let mut inputs = inputs.collect::<Result<Vec<_>, _>>()?.into_iter();
        let mut next = || inputs.next().unwrap_or_default();

        let mut picture = match &step.primitive {
            Primitive::Merge(_) => {
                let mut all = Picture::default();
                for input in inputs {
                    all = self.stacked(all, input, is_linear)?;
                }
                all
            }
            Primitive::Blend(blend) => {
                let (over, under) = (next(), next());
                let is_mixed = !over.copies.is_empty() && !under.copies.is_empty();
                if blend.mode != BlendMode::Normal && is_mixed {
                    return Err(format!("blending with \"{}\"", blend.mode.keyword()));
                }
                self.stacked(under, over, is_linear)?
            }
            Primitive::Composite(composite) => {
                let (first, second) = (next(), next());
                match composite.operator {
                    CompositeOperator::Over => self.stacked(second, first, is_linear)?,
                    CompositeOperator::Out => self.cut(first, second, false)?,
                    CompositeOperator::Arithmetic {
                        k1: 0.0,
                        k2: -1.0,
                        k3: 1.0,
                        k4: 0.0,
                    } => self.cut(first, second, true)?,
                    other => {
                        return Err(format!("a <feComposite> with \"{}\"", other.keyword()));
                    }
                }
            }
            Primitive::Offset(offset) => match self.one(next())? {
                Some(copy) if offset.dx != 0.0 || offset.dy != 0.0 => {
                    let copy = self.whole(copy)?;
                    Copy {
                        x: copy.x + f64::from(offset.dx),
                        y: copy.y + f64::from(offset.dy),
                        ..copy
                    }
                    .into()
                }
                copy => copy.map(Picture::from).unwrap_or_default(),
            },
            Primitive::GaussianBlur(blur) => {
                let size = size_of(blur.std_dev_x, blur.std_dev_y);
                let picture = next();
                if size == NONE {
                    return Ok(Value::Picture(picture));
                }
                let Some(copy) = self.one(picture)? else {
                    return Ok(Value::Picture(Picture::default()));
                };
                let copy = self.mixed(copy, is_linear)?;
                let [across, down] = copy.blur;
                Copy {
                    blur: [across.hypot(size[0]), down.hypot(size[1])],
                    ..copy
                }
                .into()
            }
            Primitive::Morphology(spread) => {
                let size = size_of(spread.radius_x, spread.radius_y);
                let picture = next();
                if size == NONE {
                    return Ok(Value::Picture(picture));
                }
                let Some(copy) = self.one(picture)? else {
                    return Ok(Value::Picture(Picture::default()));
                };
                let mut copy = self.mixed(copy, is_linear)?;
                let size = size.map(|side| match spread.operator {
                    MorphologyOperator::Dilate => side,
                    MorphologyOperator::Erode => -side,
                });
                let turns_back =
                    (copy.spread.iter()).any(|one| size.iter().any(|other| one * other < 0.0));
                if copy.blur != NONE || turns_back {
                    let kept = Copy::of(self.keep(copy.into())?);
                    copy = self.mixed(kept, is_linear)?;
                }
                Copy {
                    spread: [copy.spread[0] + size[0], copy.spread[1] + size[1]],
                    ..copy
                }
                .into()
            }
            Primitive::DropShadow(shadow) => {
                let color = self.flood(shadow.color);
                let Some(copy) = self.one(next())? else {
                    return Ok(Value::Picture(Picture::default()));
                };
                let of = if copy == Copy::of(copy.of) {
                    copy.of
                } else {
                    self.keep(copy.into())?
                };
                let cast = Copy {
                    color: Some(color),
                    opacity: f64::from(shadow.color.a * shadow.opacity),
                    x: shadow.dx.into(),
                    y: shadow.dy.into(),
                    blur: size_of(shadow.std_dev_x, shadow.std_dev_y),
                    ..Copy::of(of)
                };
                self.stacked(cast.into(), Copy::of(of).into(), is_linear)?
            }
            Primitive::ColorMatrix(matrix) => {
                let Some(copy) = self.one(next())? else {
                    return Ok(Value::Picture(Picture::default()));
                };
                let rows = change::rows(matrix);
                let Some((rows, [0.0, 0.0, 0.0, alpha, 0.0])) = rows
                    .as_deref()
                    .map(|rows| (rows, [15, 16, 17, 18, 19].map(|at| rows[at])))
                else {
                    return Err(
                        "a <feColorMatrix> that makes its opacity from the colours".to_owned()
                    );
                };
                let by_alpha = [3, 8, 13].into_iter().any(|at| rows[at] != 0.0);
                if by_alpha && !(copy.is_sharp() && is_opaque(&self.sources[copy.of].nodes)) {
                    return Err("a <feColorMatrix> that makes colours from the opacity".to_owned());
                }
                self.colored(copy, &Change::matrix(rows, is_linear), alpha)?
                    .into()
            }
            Primitive::ComponentTransfer(transfer) => {
                let Some(copy) = self.one(next())? else {
                    return Ok(Value::Picture(Picture::default()));
                };
                let Some(alpha) = change::fading(&transfer.alpha) else {
                    return Err("a <feFuncA> that does more than make it less opaque".to_owned());
                };
                let curves = [&transfer.red, &transfer.green, &transfer.blue];
                self.colored(copy, &Change::curves(curves, is_linear), alpha)?
                    .into()
            }
            other => return Err(format!("a <{}>", name(other))),
        };
        picture.copies.retain(|copy| copy.opacity > 0.0);
        Ok(Value::Picture(picture))
    }

    /// In other colours, and `alpha` times as opaque.
    fn colored(&mut self, mut copy: Copy, change: &Change, alpha: f32) -> Result<Copy, String> {
        if let Some(color) = change.only() {
            copy.color = Some((self.color)(color));
            copy.linear = None;
        } else if !change.is_none() {
            copy = self.changed(copy, change)?;
        }
        if alpha >= SOLID && copy.is_sharp() {
            copy.solid = true;
        } else if alpha > 1.0 {
            return Err("a step that makes it more opaque".to_owned());
        } else {
            copy.opacity *= f64::from(alpha.max(0.0));
        }
        Ok(copy)
    }

    fn changed(&mut self, copy: Copy, change: &Change) -> Result<Copy, String> {
        if let Some(color) = copy.color {
            return Ok(Copy {
                color: Some(change.color(color)?),
                ..copy
            });
        }
        let source = self.sources[copy.of].clone();
        let nodes = change.nodes(&source.nodes)?;
        let mut layers = Vec::new();
        add_layers(&source.nodes, false, &mut layers);
        let can_mix = |one: &Layer, other: &Layer, is_linear: bool| {
            (one.colors.iter()).all(|one| {
                (other.colors.iter()).all(|other| change.allows_mix(*one, *other, is_linear))
            })
        };
        let can_all_mix = |is_linear: bool| {
            (layers.iter()).all(|one| layers.iter().all(|other| can_mix(one, other, is_linear)))
        };
        let can_change_first = (layers.iter().enumerate()).all(|(index, over)| {
            (!over.is_sheer
                || layers[..index]
                    .iter()
                    .all(|under| can_mix(over, under, false)))
                && (!over.is_blurred || can_mix(over, over, false))
        });
        if !can_change_first || copy.blur != NONE && !can_all_mix(copy.linear == Some(true)) {
            return Err(
                "to change colours that show through one another: change them in the file"
                    .to_owned(),
            );
        }
        self.sources.push(Filtered { nodes, ..source });
        Ok(Copy {
            of: self.sources.len() - 1,
            ..copy
        })
    }

    /// What's left of a shadow outside of its shapes, or what it leaves of those.
    fn cut(&mut self, cast: Picture, by: Picture, inner: bool) -> Result<Picture, String> {
        let (cast, by) = match (self.one(cast)?, self.one(by)?) {
            (Some(cast), Some(by)) => (cast, by),
            (cast, by) => {
                let left = if inner { by } else { cast };
                return Ok(left.map(Picture::from).unwrap_or_default());
            }
        };
        let is_same =
            cast.of == by.of && (cast.solid == by.solid || is_opaque(&self.sources[by.of].nodes));
        if !by.is_in_place() || cast.is_cut() || inner && cast.opacity < 1.0 || !is_same {
            return Err("a <feComposite> that cuts something else than a shadow".to_owned());
        }
        Ok(Copy {
            color: if inner && by.color != cast.color {
                None
            } else {
                cast.color
            },
            inner,
            knockout: !inner,
            ..cast
        }
        .into())
    }

    fn flood(&mut self, color: Flood) -> Color {
        (self.color)([color.r, color.g, color.b].map(|part| (part * 255.0).round() as u8))
    }

    /// The one thing in a picture. What's made of several is a source from then on.
    fn one(&mut self, mut picture: Picture) -> Result<Option<Copy>, String> {
        if picture.copies.len() > 1 {
            return Ok(Some(Copy::of(self.keep(picture)?)));
        }
        Ok(picture.copies.pop())
    }

    /// Something that can still be moved or blurred.
    fn whole(&mut self, copy: Copy) -> Result<Copy, String> {
        if copy.is_cut() {
            return Ok(Copy::of(self.keep(copy.into())?));
        }
        Ok(copy)
    }

    /// Something that can be blurred or spread in this colour space.
    fn mixed(&mut self, copy: Copy, is_linear: bool) -> Result<Copy, String> {
        let mut copy = self.whole(copy)?;
        if copy.color.is_none() && has_several(self.colors(&copy)) {
            if copy.linear == Some(!is_linear) {
                copy = Copy::of(self.keep(copy.into())?);
            }
            copy.linear = Some(is_linear);
        }
        Ok(copy)
    }

    /// Something that can lie over or under more in this colour space.
    fn settled(&mut self, picture: Picture, is_linear: bool) -> Result<Picture, String> {
        if picture.linear == Some(!is_linear) {
            return Ok(Copy::of(self.keep(picture)?).into());
        }
        Ok(picture)
    }

    /// What's left of something in the region of the filter.
    fn within(&self, all: Filtered, lost: f64) -> Filtered {
        let Some(region) = self.place.region else {
            return all;
        };
        let slack = self.place.size * lost / self.place.matrix.scale();
        if region.covers(all.area, slack) {
            return all;
        }
        Filtered {
            nodes: behind(all.nodes, vec![self.place.edge.clone()], MaskType::Alpha),
            area: all.area.both(region),
        }
    }

    /// The same for a step's result, when another moves it on.
    fn ended(&mut self, picture: Picture) -> Result<Picture, String> {
        if picture.copies.iter().all(Copy::is_in_place) {
            return Ok(picture);
        }
        let all = self.build(picture.clone())?;
        let count = all.nodes.len();
        let area = all.area;
        let within = self.within(all, self.lost);
        if within.area == area && within.nodes.len() == count {
            return Ok(picture);
        }
        self.sources.push(within);
        Ok(Copy::of(self.sources.len() - 1).into())
    }

    /// How far a copy goes, as far as anyone can see.
    fn area(&self, copy: &Copy) -> Area {
        let source = self.sources[copy.of].area;
        if copy.inner {
            return source;
        }
        let soft = copy.blur.map(|side| SEEN * side);
        source.grown(copy.spread).moved(copy.x, copy.y).grown(soft)
    }

    fn keep(&mut self, picture: Picture) -> Result<usize, String> {
        let built = self.build(picture)?;
        self.sources.push(built);
        Ok(self.sources.len() - 1)
    }

    /// One picture over another.
    fn stacked(
        &mut self,
        under: Picture,
        over: Picture,
        is_linear: bool,
    ) -> Result<Picture, String> {
        if under.copies.is_empty() {
            return Ok(over);
        }
        let mixed = (over.copies.iter()).flat_map(|copy| self.soft_colors(copy));
        let mixed: Vec<Color> = mixed.collect();
        let others = (under.copies.iter()).flat_map(|copy| self.colors(copy));
        let linear = if !mixed.is_empty() && has_several(mixed.iter().copied().chain(others)) {
            Some(is_linear)
        } else {
            under.linear.or(over.linear)
        };
        let (mut under, over) = match linear {
            Some(is_linear) => (
                self.settled(under, is_linear)?,
                self.settled(over, is_linear)?,
            ),
            None => (under, over),
        };
        under.copies.extend(over.copies);
        under.linear = linear;
        Ok(under)
    }

    fn colors(&self, copy: &Copy) -> Vec<Color> {
        match copy.color {
            Some(color) => vec![color],
            None => colors_of(&self.sources[copy.of].nodes),
        }
    }

    /// The colours through which something else shows.
    fn soft_colors(&self, copy: &Copy) -> Vec<Color> {
        if copy.color.is_some() || copy.blur != NONE || copy.opacity < 1.0 {
            self.colors(copy)
        } else {
            soft_colors_of(&self.sources[copy.of].nodes)
        }
    }

    fn build(&self, picture: Picture) -> Result<Filtered, String> {
        /// What's drawn of one source, and whether the shapes themselves are there yet.
        struct Part {
            of: usize,
            group: Group,
            is_shown: bool,
        }
        let mut parts: Vec<Part> = Vec::new();
        let mut area: Option<Area> = None;
        let is_linear = picture.linear == Some(true);
        for copy in &picture.copies {
            let own = self.area(copy);
            area = Some(area.map_or(own, |area| area.and(own)));

            let last = parts.last_mut().filter(|part| {
                let Group {
                    spread,
                    blur,
                    opacity,
                    transform,
                    ..
                } = &part.group;
                part.of == copy.of
                    && [*spread, *blur] == [NONE; 2]
                    && *opacity == 1.0
                    && transform.is_none()
            });
            let has_inner = |part: &Part| part.group.shadows.iter().any(|shadow| shadow.inner);
            let new = |is_shown: bool| Part {
                of: copy.of,
                group: Group {
                    shadow_only: !is_shown,
                    ..Group::of(self.sources[copy.of].nodes.clone())
                },
                is_shown,
            };
            let (spread, blur) = (self.length(copy.spread), self.length(copy.blur));
            let [a, b, c, d, ..] = self.place.matrix.0;
            let [x, y] = [a * copy.x + c * copy.y, b * copy.x + d * copy.y]
                .map(|number| rounded(number, decimals_for(self.place.size)));
            if let Some(color) = copy.color {
                let shadow = Shadow {
                    color,
                    opacity: rounded(copy.opacity, OPACITY_DECIMALS),
                    x,
                    y,
                    spread,
                    blur,
                    inner: copy.inner,
                    solid: copy.solid,
                    knockout: copy.knockout,
                };
                match last {
                    Some(part) if copy.inner || !part.is_shown && !has_inner(part) => {
                        part.group.shadows.push(shadow);
                    }
                    _ => {
                        let mut part = new(false);
                        part.group.shadows.push(shadow);
                        part.group.linear = is_linear;
                        parts.push(part);
                    }
                }
                continue;
            }
            if copy.is_cut() || copy.solid {
                return Err("a copy in its own colours that's cut or made opaque".to_owned());
            }
            match last {
                Some(part) if !part.is_shown && !has_inner(part) && copy.is_in_place() => {
                    part.is_shown = true;
                    part.group.shadow_only = false;
                }
                _ => {
                    let mut part = new(true);
                    part.group.spread = spread;
                    part.group.blur = blur;
                    part.group.linear = copy.linear.unwrap_or(is_linear);
                    if (x, y) != (0.0, 0.0) {
                        part.group.transform = Some([1.0, 0.0, 0.0, 1.0, x, y]);
                    }
                    part.group.opacity = rounded(copy.opacity, OPACITY_DECIMALS);
                    parts.push(part);
                }
            }
        }
        let is_alone = parts.len() == 1;
        let mut nodes = Vec::new();
        for mut part in parts {
            // Without these the edges are smoother.
            if is_opaque(&part.group.shapes) {
                for shadow in &mut part.group.shadows {
                    shadow.solid = false;
                    shadow.knockout &= !part.is_shown;
                }
            }
            nodes.extend(part.group.tidied(is_linear && !is_alone));
        }
        if is_linear && !is_alone {
            nodes = vec![Node::Group(Group {
                linear: true,
                ..Group::of(nodes)
            })];
        }
        if count(&nodes) > MOST_COPIES * self.place.shapes {
            return Err("so many steps that each add to the last".to_owned());
        }
        Ok(Filtered {
            nodes,
            area: area.unwrap_or(Area::NONE),
        })
    }

    /// How far something goes in the drawing.
    fn length(&self, [across, down]: Size) -> Size {
        let matrix = self.place.matrix;
        let [a, b, c, d, ..] = matrix.0.map(f64::abs);
        let size = match matrix.even_scale() {
            Some(scale) if across == down => [across * scale; 2],
            _ => [a * across + c * down, b * across + d * down],
        };
        size.map(|side| rounded(side, decimals_for(self.place.size)))
    }
}

impl Group {
    /// The simplest that looks the same. `is_apart` is for one that has to stay a group.
    fn tidied(mut self, is_apart: bool) -> Vec<Node> {
        let mixes = !self.shadows.is_empty() || [self.spread, self.blur] != [NONE; 2];
        self.linear &= mixes;
        // What's in it was mixed before the filter, and not in linear RGB.
        let has_groups = (self.shapes.iter()).any(|node| matches!(node, Node::Group(_)));
        if self.linear && has_groups && self.shapes.len() > 1 {
            self.shapes = vec![Node::Group(Group::of(self.shapes))];
        }
        if !is_apart && self == Group::of(self.shapes.clone()) {
            self.shapes
        } else {
            vec![Node::Group(self)]
        }
    }
}

/// What's below 0 does nothing.
fn size_of(x: f32, y: f32) -> Size {
    [x, y].map(|side| side.max(0.0).into())
}

fn is_shape_opaque(shape: &Shape) -> bool {
    shape.opacity == 1.0 && (shape.paints().flat_map(Paint::stops)).all(|stop| stop.opacity == 1.0)
}

/// Whether nothing shows through them. A see-through shape may lie on an opaque one of the same form.
fn is_opaque(nodes: &[Node]) -> bool {
    let is_covered = |over: &Shape| {
        over.stroke.is_none()
            && nodes.iter().any(|node| {
                matches!(node, Node::Shape(under) if under.fill.is_some()
                    && under.path == over.path
                    && is_shape_opaque(under))
            })
    };
    nodes.iter().all(|node| match node {
        Node::Shape(shape) => is_shape_opaque(shape) || is_covered(shape),
        Node::Group(group) => {
            let is_mask_opaque =
                |mask: &Mask| mask.kind == MaskType::Alpha && is_opaque(&mask.shapes);
            group.opacity == 1.0
                && group.blur == NONE
                && group.shadows.is_empty()
                && group.mask.as_ref().is_none_or(is_mask_opaque)
                && is_opaque(&group.shapes)
        }
    })
}

/// The colours of what isn't opaque.
fn soft_colors_of(nodes: &[Node]) -> Vec<Color> {
    if is_opaque(nodes) {
        return Vec::new();
    }
    let colors = nodes.iter().flat_map(|node| match node {
        Node::Group(group)
            if group.blur == NONE && group.opacity == 1.0 && group.mask.is_none() =>
        {
            let shadows = group.shadows.iter().map(|shadow| shadow.color);
            shadows.chain(soft_colors_of(&group.shapes)).collect()
        }
        node if is_opaque(std::slice::from_ref(node)) => Vec::new(),
        node => colors_of(std::slice::from_ref(node)),
    });
    colors.collect()
}

/// What lies over what came before it.
struct Layer {
    colors: Vec<Color>,
    /// Whether that shows through it.
    is_sheer: bool,
    /// Whether its own colours run into one another.
    is_blurred: bool,
}

fn add_layers(nodes: &[Node], is_sheer: bool, layers: &mut Vec<Layer>) {
    for node in nodes {
        match node {
            Node::Group(group) => {
                let cuts = |mask: &Mask| mask.kind == MaskType::Alpha && is_opaque(&mask.shapes);
                let is_sheer =
                    is_sheer || group.opacity < 1.0 || !group.mask.as_ref().is_none_or(cuts);
                let add_shadows = |inner: bool, layers: &mut Vec<Layer>| {
                    let shadows = group.shadows.iter().filter(|shadow| shadow.inner == inner);
                    layers.extend(shadows.map(|shadow| Layer {
                        colors: vec![shadow.color],
                        is_sheer: is_sheer || shadow.blur != NONE || shadow.opacity < 1.0,
                        is_blurred: false,
                    }));
                };
                add_shadows(false, layers);
                let mut shown = Vec::new();
                if !group.shadow_only {
                    add_layers(&group.shapes, is_sheer, &mut shown);
                }
                if group.blur != NONE {
                    shown = vec![Layer {
                        colors: shown.into_iter().flat_map(|layer| layer.colors).collect(),
                        is_sheer: true,
                        is_blurred: true,
                    }];
                }
                layers.extend(shown);
                add_shadows(true, layers);
            }
            Node::Shape(shape) => {
                for paint in shape.paints() {
                    let colors = match paint {
                        Paint::Color(color) => vec![*color],
                        paint => paint.stops().iter().map(|stop| stop.color).collect(),
                    };
                    layers.push(Layer {
                        colors,
                        is_sheer: is_sheer || !is_shape_opaque(shape),
                        is_blurred: false,
                    });
                }
            }
        }
    }
}

fn colors_of(nodes: &[Node]) -> Vec<Color> {
    let colors = nodes.iter().flat_map(|node| match node {
        Node::Group(group) => {
            let shown = if group.shadow_only {
                Vec::new()
            } else {
                colors_of(&group.shapes)
            };
            let shadows = group.shadows.iter().map(|shadow| shadow.color);
            shadows.chain(shown).collect::<Vec<_>>()
        }
        Node::Shape(shape) => {
            let plain = shape.paints().filter_map(|paint| match paint {
                Paint::Color(color) => Some(*color),
                _ => None,
            });
            let stops = shape.paints().flat_map(Paint::stops);
            plain.chain(stops.map(|stop| stop.color)).collect()
        }
    });
    colors.collect()
}

/// Whether what it makes lies elsewhere than what it's given.
fn goes_further<I>(step: &Primitive<I>) -> bool {
    matches!(
        step,
        Primitive::Offset(_)
            | Primitive::GaussianBlur(_)
            | Primitive::DropShadow(_)
            | Primitive::Morphology(_)
    )
}

/// Whether it takes one thing out of another.
fn cuts<I>(step: &Step<I>) -> bool {
    matches!(&step.primitive, Primitive::Composite(composite)
        if matches!(composite.operator, CompositeOperator::Out | CompositeOperator::Arithmetic { .. }))
}

fn has_several(colors: impl IntoIterator<Item = Color>) -> bool {
    let mut colors = colors.into_iter();
    let first = colors.next();
    colors.any(|color| Some(color) != first)
}

fn count(nodes: &[Node]) -> usize {
    let counts = nodes.iter().map(|node| match node {
        Node::Group(group) => 1 + count(&group.shapes),
        Node::Shape(_) => 1,
    });
    counts.sum()
}

fn name<I>(step: &Primitive<I>) -> &'static str {
    match step {
        Primitive::Blend(_) => "feBlend",
        Primitive::ColorMatrix(_) => "feColorMatrix",
        Primitive::ComponentTransfer(_) => "feComponentTransfer",
        Primitive::Composite(_) => "feComposite",
        Primitive::ConvolveMatrix(_) => "feConvolveMatrix",
        Primitive::DiffuseLighting(_) => "feDiffuseLighting",
        Primitive::DisplacementMap(_) => "feDisplacementMap",
        Primitive::DropShadow(_) => "feDropShadow",
        Primitive::Flood(_) => "feFlood",
        Primitive::GaussianBlur(_) => "feGaussianBlur",
        Primitive::Image(_) => "feImage",
        Primitive::Merge(_) => "feMerge",
        Primitive::Morphology(_) => "feMorphology",
        Primitive::Offset(_) => "feOffset",
        Primitive::SpecularLighting(_) => "feSpecularLighting",
        Primitive::Tile(_) => "feTile",
        Primitive::Turbulence(_) => "feTurbulence",
    }
}

impl From<Rect> for Area {
    fn from(rect: Rect) -> Self {
        let [left, top, width, height] = [rect.x, rect.y, rect.width, rect.height].map(f64::from);
        Area {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }
}
