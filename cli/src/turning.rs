//! Has the parts of a path go round so that what's filled always lies on the same side.
//!
//! The runtime adds up what each edge covers of a pixel. That's exact when crossing an edge always leads from nothing into
//! the shape or back. Where two parts meet in one pixel and go round in opposite ways, or lie over each other by the
//! even-odd rule, it isn't, and a seam shows.

use usvg::tiny_skia_path::{Path, PathBuilder, PathSegment, Point};

/// How many lines stand for a curve here.
const STEPS: usize = 12;
/// How far beside an edge it's looked at, as a part of the path's size.
const BESIDE: f64 = 5e-5;
/// Where along an edge.
const SPOTS: [f64; 3] = [0.1, 0.5, 0.9];
/// How much of the edges may be wrong, as those of two parts that were meant to touch can just cross.
const SLACK: f64 = 0.002;
/// Into how many rows and columns the path is divided, to look at the middle of each.
const GRID: usize = 64;
/// Such a path isn't an icon, and would take long.
const MOST_EDGES: usize = 200_000;

type Place = (f64, f64);

struct Edge {
    from: Place,
    to: Place,
    part: usize,
}

/// Edges by the rows that they're in, so that only a few have to be looked at for each place.
struct Edges {
    all: Vec<Edge>,
    rows: Vec<Vec<usize>>,
    top: f64,
    high: f64,
}

impl Edges {
    fn new(all: Vec<Edge>, top: f64, bottom: f64) -> Edges {
        let count = (all.len() / 4).clamp(1, 4096);
        let mut edges = Edges {
            rows: vec![Vec::new(); count],
            top,
            high: (bottom - top) / count as f64,
            all,
        };
        for (index, edge) in edges.all.iter().enumerate() {
            let (first, last) = (edge.from.1.min(edge.to.1), edge.from.1.max(edge.to.1));
            for row in edges.row(first)..=edges.row(last) {
                edges.rows[row].push(index);
            }
        }
        edges
    }

    fn row(&self, y: f64) -> usize {
        (((y - self.top) / self.high).max(0.0) as usize).min(self.rows.len() - 1)
    }

    /// How often all parts go round a place, each as often as `turns` says.
    fn winding(&self, (x, y): Place, turns: &[i32]) -> i32 {
        self.rows[self.row(y)]
            .iter()
            .map(|&index| {
                let Edge { from, to, part } = &self.all[index];
                if (from.1 <= y) == (to.1 <= y) {
                    return 0;
                }
                let at = from.0 + (y - from.1) / (to.1 - from.1) * (to.0 - from.0);
                match at < x {
                    true if to.1 > from.1 => turns[*part],
                    true => -turns[*part],
                    false => 0,
                }
            })
            .sum()
    }
}

/// The same area by the nonzero rule, or nothing when that can't be had by only turning parts round. With `keeps_all` none
/// of them is left out, for a path that has a line as well.
pub fn turned(path: &Path, is_even_odd: bool, keeps_all: bool) -> Option<Path> {
    let parts = parts_of(path);
    if parts.len() < 2 && !is_even_odd {
        return None;
    }
    let bounds = path.bounds();
    let (left, top) = (f64::from(bounds.left()), f64::from(bounds.top()));
    let (width, height) = (f64::from(bounds.width()), f64::from(bounds.height()));
    let all: Vec<Edge> = (parts.iter().enumerate())
        .flat_map(|(part, segments)| edges_of(segments, part))
        .collect();
    if all.len() > MOST_EDGES || width == 0.0 || height == 0.0 {
        return None;
    }
    let edges = Edges::new(all, top, top + height);
    let beside = width.max(height) * BESIDE;
    let as_drawn = vec![1; parts.len()];
    let is_filled = |winding: i32| {
        if is_even_odd {
            winding % 2 != 0
        } else {
            winding != 0
        }
    };

    // The places at both sides of each edge, and how much of the path they speak for.
    let sides: Vec<(usize, f64, [Place; 2])> = (edges.all.iter())
        .flat_map(|edge| {
            let (x, y) = (edge.to.0 - edge.from.0, edge.to.1 - edge.from.1);
            let length = x.hypot(y);
            SPOTS.map(|spot| {
                let (at_x, at_y) = (edge.from.0 + x * spot, edge.from.1 + y * spot);
                let (off_x, off_y) = (-y / length * beside, x / length * beside);
                let places = [(at_x + off_x, at_y + off_y), (at_x - off_x, at_y - off_y)];
                (edge.part, length / SPOTS.len() as f64, places)
            })
        })
        .collect();
    let total: f64 = sides.iter().map(|(_, length, _)| length).sum();

    // How much of each part has only its one side filled, and how much only its other.
    let mut lengths = vec![[0.0; 2]; parts.len()];
    for (part, length, places) in &sides {
        match places.map(|place| is_filled(edges.winding(place, &as_drawn))) {
            [true, false] => lengths[*part][0] += length,
            [false, true] => lengths[*part][1] += length,
            _ => {}
        }
    }
    let turns: Vec<i32> = (lengths.iter())
        .map(
            |[one, other]| match one.max(*other) > total * SLACK / 10.0 {
                true if one >= other => 1,
                true => -1,
                false => 0,
            },
        )
        .collect();
    if keeps_all && turns.contains(&0) {
        return None;
    }

    let is_right = |place: Place| {
        let winding = edges.winding(place, &turns);
        if is_filled(edges.winding(place, &as_drawn)) {
            winding < 0
        } else {
            winding == 0
        }
    };
    let wrong: f64 = (sides.iter())
        .filter(|(_, _, places)| !places.iter().all(|place| is_right(*place)))
        .map(|(_, length, _)| length)
        .sum();
    let is_same = wrong <= total * SLACK
        && (0..GRID * GRID).all(|index| {
            // A little off the middle, as an edge often goes right through that.
            is_right((
                left + width * ((index % GRID) as f64 + 0.513) / GRID as f64,
                top + height * ((index / GRID) as f64 + 0.487) / GRID as f64,
            ))
        });
    if !is_same {
        return None;
    }

    let mut builder = PathBuilder::new();
    for (segments, turn) in parts.iter().zip(&turns) {
        match turn {
            1 => segments
                .iter()
                .for_each(|segment| push(&mut builder, *segment)),
            -1 => push_reversed(&mut builder, segments),
            _ => {}
        }
    }
    builder.finish()
}

/// What's drawn between one move and the next.
fn parts_of(path: &Path) -> Vec<Vec<PathSegment>> {
    let mut parts: Vec<Vec<PathSegment>> = Vec::new();
    for segment in path.segments() {
        match parts.last_mut() {
            Some(part) if !matches!(segment, PathSegment::MoveTo(_)) => part.push(segment),
            _ => parts.push(vec![segment]),
        }
    }
    parts.retain(|part| part.len() > 1);
    parts
}

fn edges_of(segments: &[PathSegment], part: usize) -> Vec<Edge> {
    let place = |point: Point| (f64::from(point.x), f64::from(point.y));
    let mut corners: Vec<Place> = Vec::new();
    for segment in segments {
        let from = corners.last().copied().unwrap_or_default();
        let along = |t: f64, places: &[Place]| {
            let mut left = places.to_vec();
            while left.len() > 1 {
                left = (left.windows(2))
                    .map(|two| {
                        (
                            two[0].0 + (two[1].0 - two[0].0) * t,
                            two[0].1 + (two[1].1 - two[0].1) * t,
                        )
                    })
                    .collect();
            }
            left[0]
        };
        let curve = |places: &[Place]| {
            (1..=STEPS)
                .map(|step| along(step as f64 / STEPS as f64, places))
                .collect::<Vec<_>>()
        };
        match *segment {
            PathSegment::MoveTo(to) | PathSegment::LineTo(to) => corners.push(place(to)),
            PathSegment::QuadTo(handle, to) => {
                corners.extend(curve(&[from, place(handle), place(to)]));
            }
            PathSegment::CubicTo(first, last, to) => {
                corners.extend(curve(&[from, place(first), place(last), place(to)]));
            }
            PathSegment::Close => {}
        }
    }
    (0..corners.len())
        .map(|index| Edge {
            from: corners[index],
            to: corners[(index + 1) % corners.len()],
            part,
        })
        .filter(|edge| edge.from != edge.to)
        .collect()
}

fn push(builder: &mut PathBuilder, segment: PathSegment) {
    match segment {
        PathSegment::MoveTo(to) => builder.move_to(to.x, to.y),
        PathSegment::LineTo(to) => builder.line_to(to.x, to.y),
        PathSegment::QuadTo(handle, to) => builder.quad_to(handle.x, handle.y, to.x, to.y),
        PathSegment::CubicTo(first, last, to) => {
            builder.cubic_to(first.x, first.y, last.x, last.y, to.x, to.y);
        }
        PathSegment::Close => builder.close(),
    }
}

fn push_reversed(builder: &mut PathBuilder, segments: &[PathSegment]) {
    let end_of = |segment: &PathSegment| match *segment {
        PathSegment::MoveTo(to)
        | PathSegment::LineTo(to)
        | PathSegment::QuadTo(_, to)
        | PathSegment::CubicTo(_, _, to) => Some(to),
        PathSegment::Close => None,
    };
    let is_closed = matches!(segments.last(), Some(PathSegment::Close));
    let segments = &segments[..segments.len() - usize::from(is_closed)];
    let Some(end) = segments.last().and_then(end_of) else {
        return;
    };
    builder.move_to(end.x, end.y);
    for pair in segments.windows(2).rev() {
        let Some(to) = end_of(&pair[0]) else {
            continue;
        };
        push(
            builder,
            match pair[1] {
                PathSegment::QuadTo(handle, _) => PathSegment::QuadTo(handle, to),
                PathSegment::CubicTo(first, last, _) => PathSegment::CubicTo(last, first, to),
                _ => PathSegment::LineTo(to),
            },
        );
    }
    if is_closed {
        builder.close();
    }
}
