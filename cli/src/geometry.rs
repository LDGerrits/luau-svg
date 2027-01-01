use usvg::tiny_skia_path::{Path, PathSegment, Point};

/// `a b c d e f`, as in an SVG.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix(pub [f64; 6]);

/// How far a matrix may be from turning and scaling alone, as a part of its scale.
const SIMILAR: f64 = 1e-4;

impl Matrix {
    pub const SAME: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// What `inner` does first, and then this.
    pub fn then(self, inner: impl Into<Matrix>) -> Matrix {
        let [a, b, c, d, e, f] = self.0;
        let [g, h, i, j, k, l] = inner.into().0;
        Matrix([
            a * g + c * h,
            b * g + d * h,
            a * i + c * j,
            b * i + d * j,
            a * k + c * l + e,
            b * k + d * l + f,
        ])
    }

    pub fn at(self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + c * y + e, b * x + d * y + f)
    }

    pub fn determinant(self) -> f64 {
        let [a, b, c, d, ..] = self.0;
        a * d - b * c
    }

    pub fn inverse(self) -> Option<Matrix> {
        let [a, b, c, d, e, f] = self.0;
        let size = self.determinant();
        (size != 0.0 && size.is_finite()).then(|| {
            Matrix([
                d / size,
                -b / size,
                -c / size,
                a / size,
                (c * f - d * e) / size,
                (b * e - a * f) / size,
            ])
        })
    }

    /// The most that it makes anything longer.
    pub fn scale(self) -> f64 {
        let [a, b, c, d, ..] = self.0;
        let (sum, half) = (a * a + b * b + c * c + d * d, self.determinant());
        ((sum + (sum * sum - 4.0 * half * half).max(0.0).sqrt()) / 2.0).sqrt()
    }

    /// Whether what's upright stays so, or is turned by a quarter or a half.
    pub fn is_upright(self) -> bool {
        let [a, b, c, d, ..] = self.0.map(f64::abs);
        let slack = a.max(b).max(c).max(d) * SIMILAR;
        b.max(c) <= slack || a.max(d) <= slack
    }

    /// How much larger it makes everything, when that's as much in every direction.
    pub fn even_scale(self) -> Option<f64> {
        let [a, b, c, d, ..] = self.0;
        let (across, down) = (a * a + b * b, c * c + d * d);
        let most = across.max(down);
        let is_even =
            (across - down).abs() <= most * SIMILAR && (a * c + b * d).abs() <= most * SIMILAR;
        is_even.then(|| self.determinant().abs().sqrt())
    }
}

impl From<usvg::Transform> for Matrix {
    fn from(from: usvg::Transform) -> Self {
        Matrix([from.sx, from.ky, from.kx, from.sy, from.tx, from.ty].map(f64::from))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Area {
    pub const NONE: Area = Area {
        left: f64::INFINITY,
        top: f64::INFINITY,
        right: f64::NEG_INFINITY,
        bottom: f64::NEG_INFINITY,
    };

    /// The smallest that all of these are in.
    fn round(corners: impl IntoIterator<Item = (f64, f64)>) -> Area {
        corners.into_iter().fold(Area::NONE, |area, (x, y)| Area {
            left: area.left.min(x),
            top: area.top.min(y),
            right: area.right.max(x),
            bottom: area.bottom.max(y),
        })
    }

    fn corners(self) -> [(f64, f64); 4] {
        let Area {
            left,
            top,
            right,
            bottom,
        } = self;
        [(left, top), (right, top), (right, bottom), (left, bottom)]
    }

    pub fn through(self, matrix: Matrix) -> Area {
        Area::round(self.corners().map(|(x, y)| matrix.at(x, y)))
    }

    pub fn both(self, other: Area) -> Area {
        Area {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    /// The smallest that both are in.
    pub fn and(self, other: Area) -> Area {
        Area::round(self.corners().into_iter().chain(other.corners()))
    }

    pub fn moved(self, x: f64, y: f64) -> Area {
        Area {
            left: self.left + x,
            top: self.top + y,
            right: self.right + x,
            bottom: self.bottom + y,
        }
    }

    /// Further on each side, or less far, down to a line or a point.
    pub fn grown(self, [across, down]: [f64; 2]) -> Area {
        let across = across.max((self.left - self.right) / 2.0);
        let down = down.max((self.top - self.bottom) / 2.0);
        Area {
            left: self.left - across,
            top: self.top - down,
            right: self.right + across,
            bottom: self.bottom + down,
        }
    }

    /// Whether nothing of `other` sticks out further than `slack`.
    pub fn covers(self, other: Area, slack: f64) -> bool {
        let is_nothing = other.left >= other.right || other.top >= other.bottom;
        is_nothing
            || self.left <= other.left + slack
                && self.top <= other.top + slack
                && self.right >= other.right - slack
                && self.bottom >= other.bottom - slack
    }
}

impl From<usvg::Rect> for Area {
    fn from(rect: usvg::Rect) -> Self {
        Area {
            left: rect.left().into(),
            top: rect.top().into(),
            right: rect.right().into(),
            bottom: rect.bottom().into(),
        }
    }
}

/// How many decimals make one ten-thousandth of `size`.
pub fn decimals_for(size: f64) -> i32 {
    if size > 0.0 && size.is_finite() {
        (4.0 - size.log10()).ceil().clamp(0.0, 9.0) as i32
    } else {
        4
    }
}

pub fn rounded(number: f64, decimals: i32) -> f64 {
    let by = 10f64.powi(decimals);
    // Adding 0 makes one of -0.
    (number * by).round() / by + 0.0
}

/// The area of a path that is an upright rectangle and nothing more.
pub fn rectangle(path: &Path, matrix: Matrix) -> Option<Area> {
    let mut corners = Vec::new();
    for (index, segment) in path.segments().enumerate() {
        match segment {
            PathSegment::MoveTo(to) if index == 0 => corners.push(at(matrix, to)),
            PathSegment::LineTo(to) => corners.push(at(matrix, to)),
            PathSegment::Close => {}
            _ => return None,
        }
    }
    if corners.len() == 5 && corners[0] == corners[4] {
        corners.pop();
    }
    let area = Area::round(corners.iter().copied());
    let slack = (area.right - area.left).max(area.bottom - area.top) * 1e-6;
    let is_near = |(x, y): (f64, f64), (to_x, to_y): (f64, f64)| {
        (x - to_x).abs() <= slack && (y - to_y).abs() <= slack
    };
    let round = area.corners();
    let is_rectangle = corners.len() == 4
        && (0..4).any(|from| {
            (0..4).all(|index| is_near(corners[index], round[(from + index) % 4]))
                || (0..4).all(|index| is_near(corners[index], round[(from + 4 - index) % 4]))
        });
    is_rectangle.then_some(area)
}

fn at(matrix: Matrix, point: Point) -> (f64, f64) {
    matrix.at(point.x.into(), point.y.into())
}

/// The `d` of a path, in absolute commands.
pub fn path_data(path: &Path, matrix: Matrix, decimals: i32) -> String {
    let place = |point: Point| {
        let (x, y) = at(matrix, point);
        (rounded(x, decimals), rounded(y, decimals))
    };
    let mut data = String::new();
    let (mut start, mut from) = ((0.0, 0.0), (0.0, 0.0));
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(to) => {
                from = place(to);
                start = from;
                add(&mut data, 'M', &[from.0, from.1]);
            }
            PathSegment::LineTo(to) => {
                let to = place(to);
                match (to.0 == from.0, to.1 == from.1) {
                    (_, true) => add(&mut data, 'H', &[to.0]),
                    (true, _) => add(&mut data, 'V', &[to.1]),
                    _ => add(&mut data, 'L', &[to.0, to.1]),
                }
                from = to;
            }
            PathSegment::QuadTo(handle, to) => {
                let (handle, to) = (place(handle), place(to));
                add(&mut data, 'Q', &[handle.0, handle.1, to.0, to.1]);
                from = to;
            }
            PathSegment::CubicTo(first, last, to) => {
                let (first, last, to) = (place(first), place(last), place(to));
                add(
                    &mut data,
                    'C',
                    &[first.0, first.1, last.0, last.1, to.0, to.1],
                );
                from = to;
            }
            PathSegment::Close => {
                data.push('Z');
                from = start;
            }
        }
    }
    data
}

fn add(data: &mut String, command: char, numbers: &[f64]) {
    data.push(command);
    for (index, number) in numbers.iter().enumerate() {
        if index > 0 && *number >= 0.0 {
            data.push(' ');
        }
        data.push_str(&number.to_string());
    }
}

/// Whether there's anything inside it to fill.
pub fn has_inside(path: &Path) -> bool {
    let bounds = path.bounds();
    if bounds.width() == 0.0 || bounds.height() == 0.0 {
        return false;
    }
    let mut lines = 0;
    path.segments().any(|segment| {
        match segment {
            PathSegment::MoveTo(_) => lines = 0,
            PathSegment::LineTo(_) => lines += 1,
            PathSegment::Close => {}
            _ => lines = 2,
        }
        lines > 1
    })
}
