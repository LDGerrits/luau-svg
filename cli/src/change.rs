use std::borrow::Cow;

use usvg::filtra_types::{ColorMatrix, TransferFunction};

use crate::colors::{to_linear, to_srgb};
use crate::drawing::*;

const OFF_MIX: f64 = 0.03;
const OFF_STOPS: f64 = 0.004;
const HALVINGS: u32 = 9;

type Parts = [f64; 3];

pub struct Change<'a> {
    how: How<'a>,
    is_linear: bool,
}

enum How<'a> {
    Matrix([[f64; 4]; 3]),
    Curves([&'a TransferFunction; 3]),
}

impl<'a> Change<'a> {
    pub fn matrix(rows: &[f32; 20], is_linear: bool) -> Self {
        let row = |at: usize| {
            let [red, green, blue, alpha, more] = [0, 1, 2, 3, 4].map(|one| rows[at + one].into());
            let more: f64 = more;
            [red, green, blue, alpha + more]
        };
        Change {
            how: How::Matrix([row(0), row(5), row(10)]),
            is_linear,
        }
    }

    pub fn curves(curves: [&'a TransferFunction; 3], is_linear: bool) -> Self {
        Change {
            how: How::Curves(curves),
            is_linear,
        }
    }

    pub fn only(&self) -> Option<[u8; 3]> {
        let is_flat = match &self.how {
            How::Matrix(rows) => rows.iter().all(|row| row[..3] == [0.0; 3]),
            How::Curves(curves) => (curves.iter()).all(|curve| match curve {
                TransferFunction::Table(values) | TransferFunction::Discrete(values) => {
                    !values.is_empty() && values.iter().all(|value| *value == values[0])
                }
                TransferFunction::Linear { slope, .. } => *slope == 0.0,
                TransferFunction::Gamma { amplitude, .. } => *amplitude == 0.0,
                TransferFunction::Identity => false,
            }),
        };
        is_flat.then(|| bytes(self.of([0.0; 3])))
    }

    pub fn is_none(&self) -> bool {
        match &self.how {
            How::Matrix(rows) => {
                *rows
                    == [
                        [1.0, 0.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0, 0.0],
                        [0.0, 0.0, 1.0, 0.0],
                    ]
            }
            How::Curves(curves) => curves.iter().all(|curve| match curve {
                TransferFunction::Identity => true,
                TransferFunction::Table(values) => values.is_empty() || **values == [0.0, 1.0],
                TransferFunction::Discrete(values) => values.is_empty(),
                TransferFunction::Linear { slope, intercept } => (*slope, *intercept) == (1.0, 0.0),
                TransferFunction::Gamma {
                    amplitude,
                    exponent,
                    offset,
                } => (*amplitude, *exponent, *offset) == (1.0, 1.0, 0.0),
            }),
        }
    }

    fn of(&self, parts: Parts) -> Parts {
        let parts = if self.is_linear {
            parts.map(to_linear)
        } else {
            parts
        };
        let changed = match &self.how {
            How::Matrix(rows) => rows.map(|[red, green, blue, more]| {
                red * parts[0] + green * parts[1] + blue * parts[2] + more
            }),
            How::Curves(curves) => [0, 1, 2].map(|at| along(curves[at], parts[at])),
        }
        .map(|part| part.clamp(0.0, 1.0));
        if self.is_linear {
            changed.map(to_srgb)
        } else {
            changed
        }
    }

    pub fn color(&self, color: Color) -> Result<Color, String> {
        match color {
            Color::Rgb(color) => Ok(Color::Rgb(bytes(self.of(parts_of(color))))),
            Color::Current => {
                Err("to change currentColor, which only the game knows: take that out".to_owned())
            }
        }
    }

    pub fn allows_mix(&self, one: Color, other: Color, is_linear: bool) -> bool {
        let (Color::Rgb(one), Color::Rgb(other)) = (one, other) else {
            return true;
        };
        let (one, other) = (parts_of(one), parts_of(other));
        [0.25, 0.5, 0.75].into_iter().all(|at| {
            let after = self.of(mixed(one, other, at, is_linear));
            let before = mixed(self.of(one), self.of(other), at, is_linear);
            distance(before, after) <= OFF_MIX
        })
    }

    pub fn nodes(&self, nodes: &[Node]) -> Result<Vec<Node>, String> {
        let changed = nodes.iter().map(|node| match node {
            Node::Shape(shape) => {
                let mut shape = shape.clone();
                let line = shape.stroke.as_mut().map(|stroke| &mut stroke.paint);
                for paint in shape.fill.as_mut().into_iter().chain(line) {
                    self.paint(paint)?;
                }
                Ok(Node::Shape(shape))
            }
            Node::Group(group) => {
                let mut group = group.clone();
                if !group.shadow_only {
                    group.shapes = self.nodes(&group.shapes)?;
                }
                for shadow in &mut group.shadows {
                    shadow.color = self.color(shadow.color)?;
                }
                Ok(Node::Group(group))
            }
        });
        changed.collect()
    }

    fn paint(&self, paint: &mut Paint) -> Result<(), String> {
        let (stops, is_linear) = match paint {
            Paint::Color(color) => {
                *color = self.color(*color)?;
                return Ok(());
            }
            Paint::Linear(gradient) => (&mut gradient.stops, gradient.linear),
            Paint::Radial(gradient) => (&mut gradient.stops, gradient.linear),
        };
        let mut changed: Vec<Stop> = Vec::new();
        for (index, stop) in stops.iter().enumerate() {
            let color = self.color(stop.color)?;
            if let Some(last) = index.checked_sub(1).map(|last| &stops[last])
                && last.offset < stop.offset
            {
                self.between(last, stop, is_linear, HALVINGS, &mut changed);
            }
            changed.push(Stop {
                color,
                ..stop.clone()
            });
        }
        *stops = changed;
        Ok(())
    }

    fn between(&self, from: &Stop, to: &Stop, is_linear: bool, left: u32, stops: &mut Vec<Stop>) {
        let (Color::Rgb(start), Color::Rgb(end)) = (from.color, to.color) else {
            return;
        };
        let (start, end) = (parts_of(start), parts_of(end));
        let is_near = [0.25, 0.5, 0.75].into_iter().all(|at| {
            let after = self.of(mixed(start, end, at, is_linear));
            let before = mixed(self.of(start), self.of(end), at, is_linear);
            distance(before, after) <= OFF_STOPS
        });
        if is_near {
            return;
        }
        if left == 0 {
            let offset = f64::midpoint(from.offset, to.offset);
            stops.extend(
                [(start, from.opacity), (end, to.opacity)].map(|(parts, opacity)| Stop {
                    offset,
                    color: Color::Rgb(bytes(self.of(parts))),
                    opacity,
                }),
            );
            return;
        }
        let middle = Stop {
            offset: f64::midpoint(from.offset, to.offset),
            color: Color::Rgb(bytes(mixed(start, end, 0.5, is_linear))),
            opacity: f64::midpoint(from.opacity, to.opacity),
        };
        self.between(from, &middle, is_linear, left - 1, stops);
        stops.push(Stop {
            color: Color::Rgb(bytes(
                self.of(parts_of(bytes(mixed(start, end, 0.5, is_linear)))),
            )),
            ..middle.clone()
        });
        self.between(&middle, to, is_linear, left - 1, stops);
    }
}

pub fn rows(matrix: &ColorMatrix) -> Option<Cow<'_, [f32; 20]>> {
    const GREY: Parts = [0.213, 0.715, 0.072];
    let (near, turned) = match matrix {
        ColorMatrix::Matrix(rows) => return Some(Cow::Borrowed(rows)),
        ColorMatrix::LuminanceToAlpha => return None,
        ColorMatrix::Saturate(amount) => (f64::from(*amount), [[0.0; 3]; 3]),
        ColorMatrix::HueRotate(angle) => {
            let (sin, cos) = f64::from(*angle).to_radians().sin_cos();
            let turned = [
                [-0.213, -0.715, 0.928],
                [0.143, 0.140, -0.283],
                [-0.787, 0.715, 0.072],
            ];
            (cos, turned.map(|row| row.map(|part| part * sin)))
        }
    };
    let mut rows = ColorMatrix::IDENTITY;
    for (at, turned) in turned.iter().enumerate() {
        for (from, grey) in GREY.iter().enumerate() {
            let own = if at == from { near } else { 0.0 };
            rows[at * 5 + from] = (grey * (1.0 - near) + own + turned[from]) as f32;
        }
    }
    Some(Cow::Owned(rows))
}

pub fn fading(alpha: &TransferFunction) -> Option<f32> {
    match alpha {
        TransferFunction::Identity => Some(1.0),
        TransferFunction::Table(values) | TransferFunction::Discrete(values)
            if values.is_empty() =>
        {
            Some(1.0)
        }
        TransferFunction::Table(values) => match **values {
            [0.0, most] => Some(most),
            _ => None,
        },
        TransferFunction::Linear {
            slope,
            intercept: 0.0,
        } => Some(*slope),
        TransferFunction::Gamma {
            amplitude,
            exponent: 1.0,
            offset: 0.0,
        } => Some(*amplitude),
        _ => None,
    }
}

fn along(curve: &TransferFunction, part: f64) -> f64 {
    match curve {
        TransferFunction::Table(values) if !values.is_empty() => {
            let along = part * (values.len() - 1) as f64;
            let at = (along as usize).min(values.len() - 1);
            let (from, to) = (values[at], values[(at + 1).min(values.len() - 1)]);
            f64::from(from) + (along - at as f64) * f64::from(to - from)
        }
        TransferFunction::Discrete(values) if !values.is_empty() => {
            let at = (part * values.len() as f64) as usize;
            values[at.min(values.len() - 1)].into()
        }
        TransferFunction::Linear { slope, intercept } => {
            f64::from(*slope) * part + f64::from(*intercept)
        }
        TransferFunction::Gamma {
            amplitude,
            exponent,
            offset,
        } => f64::from(*amplitude) * part.powf((*exponent).into()) + f64::from(*offset),
        _ => part,
    }
}

fn mixed(one: Parts, other: Parts, at: f64, is_linear: bool) -> Parts {
    [0, 1, 2].map(|part| {
        let (one, other) = (one[part], other[part]);
        if is_linear {
            to_srgb(to_linear(one) * (1.0 - at) + to_linear(other) * at)
        } else {
            one * (1.0 - at) + other * at
        }
    })
}

fn distance(one: Parts, other: Parts) -> f64 {
    (0..3)
        .map(|part| (one[part] - other[part]).abs())
        .fold(0.0, f64::max)
}

fn parts_of(color: [u8; 3]) -> Parts {
    color.map(|part| f64::from(part) / 255.0)
}

fn bytes(parts: Parts) -> [u8; 3] {
    parts.map(|part| (part * 255.0).round() as u8)
}
