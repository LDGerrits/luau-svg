//! Compiles every .svg in a folder, has the runtime draw it, and compares that with resvg's picture of the file:
//! `cargo run -p fidelity -- [folder] [--size pixels]`. What differs is put side by side in build/fidelity.

use resvg::{tiny_skia, usvg};
use std::path::{Path, PathBuf};
use std::{env, error::Error, fs, process};

/// Of the 255 that a colour goes up to: two renderers never differ more than this inside the same shape or along its edge.
const OTHER: u8 = 40;
/// More pixels than this being off, for each hundred along the side, mean that it's another picture.
const WRONG: f32 = 6.0;
/// resvg is a little off itself where edges meet within a pixel, and this many times larger it isn't. But then it has no
/// rim of what lies right under something else either, as every renderer does. So a pixel may be like either.
const FINER: u32 = 8;
/// How many of those that differ the sheet shows.
const SHOWN: usize = 24;

struct Compared {
    name: String,
    wrong: usize,
    ours: tiny_skia::Pixmap,
    theirs: tiny_skia::Pixmap,
}

fn svgs_in(folder: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            svgs_in(&path, found)?;
        } else if path.extension().is_some_and(|extension| extension == "svg") {
            found.push(path);
        }
    }
    Ok(())
}

/// Drawn `finer` times larger and averaged.
fn theirs(source: &str, size: (u32, u32), finer: u32) -> Result<tiny_skia::Pixmap, Box<dyn Error>> {
    // What the runtime is told that `currentColor` is, whatever colour the file shows itself in.
    let options = usvg::Options {
        style_sheet: Some("svg { color: #000 !important }".to_owned()),
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(source, &options, &usvg::Resolvers::default())?;
    let (width, height) = (size.0 * finer, size.1 * finer);
    let mut large = tiny_skia::Pixmap::new(width, height).ok_or("no room for a picture")?;
    let scale = tiny_skia::Transform::from_scale(
        width as f32 / tree.size().width(),
        height as f32 / tree.size().height(),
    );
    resvg::render(&tree, scale, &mut large.as_mut());

    let mut sums = vec![0_u32; (size.0 * size.1 * 4) as usize];
    for (index, value) in large.data().iter().enumerate() {
        let (pixel, part) = (index as u32 / 4, index % 4);
        let (x, y) = (pixel % width / finer, pixel / width / finer);
        sums[(y * size.0 + x) as usize * 4 + part] += u32::from(*value);
    }
    let count = finer * finer;
    let data = sums
        .iter()
        .map(|sum| ((sum + count / 2) / count) as u8)
        .collect();
    let size = tiny_skia::IntSize::from_wh(size.0, size.1).ok_or("no size")?;
    Ok(tiny_skia::Pixmap::from_vec(data, size).ok_or("no room for a picture")?)
}

fn premultiplied(mut pixels: Vec<u8>, size: (u32, u32)) -> Option<tiny_skia::Pixmap> {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = f32::from(pixel[3]) / 255.0;
        for part in &mut pixel[..3] {
            *part = (f32::from(*part) * alpha).round() as u8;
        }
    }
    tiny_skia::Pixmap::from_vec(pixels, tiny_skia::IntSize::from_wh(size.0, size.1)?)
}

/// Whether a pixel is well outside of everything that the other picture has right around it.
fn is_strange(one: &tiny_skia::Pixmap, other: &tiny_skia::Pixmap, x: u32, y: u32) -> bool {
    let (width, height) = (one.width(), one.height());
    let at = |x: u32, y: u32| ((y * width + x) * 4) as usize;
    (0..4).any(|part| {
        let own = one.data()[at(x, y) + part];
        let (mut least, mut most) = (255, 0);
        for row in y.saturating_sub(1)..=(y + 1).min(height - 1) {
            for column in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                let near = other.data()[at(column, row) + part];
                least = least.min(near);
                most = most.max(near);
            }
        }
        own < least.saturating_sub(OTHER) || own > most.saturating_add(OTHER)
    })
}

fn wrong_in(ours: &tiny_skia::Pixmap, theirs: [&tiny_skia::Pixmap; 2]) -> usize {
    (0..ours.height())
        .flat_map(|y| (0..ours.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            (theirs.iter()).all(|one| is_strange(ours, one, x, y) || is_strange(one, ours, x, y))
        })
        .count()
}

fn sheet(all: &[Compared]) -> Option<tiny_skia::Pixmap> {
    let (wide, high) = all.iter().fold((0, 0), |(wide, high), one| {
        (wide.max(one.ours.width()), high.max(one.ours.height()))
    });
    let columns = 4;
    let rows = (all.len() as u32).div_ceil(columns);
    let mut sheet = tiny_skia::Pixmap::new(columns * (wide * 2 + 20), rows * (high + 10))?;
    sheet.fill(tiny_skia::Color::from_rgba8(200, 205, 215, 255));
    for (index, one) in (0..).zip(all) {
        let (x, y) = (
            (index % columns) * (wide * 2 + 20),
            (index / columns) * (high + 10),
        );
        for (picture, past) in [(&one.ours, 0), (&one.theirs, wide + 4)] {
            sheet.draw_pixmap(
                (x + past) as i32,
                y as i32,
                picture.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                tiny_skia::Transform::identity(),
                None,
            );
        }
    }
    Some(sheet)
}

fn run() -> Result<bool, Box<dyn Error>> {
    let mut folder = PathBuf::from("tests/svg");
    let mut longest = 96.0_f32;
    let mut given = env::args().skip(1);
    while let Some(word) = given.next() {
        if word == "--size" {
            longest = given.next().ok_or("--size needs a number")?.parse()?;
        } else {
            folder = word.into();
        }
    }
    let mut files = Vec::new();
    svgs_in(&folder, &mut files)?;
    files.sort();

    let out = Path::new("build/fidelity");
    if out.exists() {
        fs::remove_dir_all(out)?;
    }
    fs::create_dir_all(out)?;
    let (mut jobs, mut drawn, mut refused) = (Vec::new(), Vec::new(), 0);
    for (index, file) in files.iter().enumerate() {
        let name = file.strip_prefix(&folder)?.display().to_string();
        let source = fs::read_to_string(file).map_err(|error| format!("{name}: {error}"))?;
        let drawing = match luau_svg::compile(&source, &luau_svg::Options::default()) {
            Ok(drawing) => drawing,
            Err(problem) => {
                refused += 1;
                println!("- {name}: {problem}");
                continue;
            }
        };
        let scale = f64::from(longest) / drawing.width.max(drawing.height);
        let size = (
            (drawing.width * scale).round().max(1.0) as u32,
            (drawing.height * scale).round().max(1.0) as u32,
        );
        let (module, pixels) = (
            out.join(format!("{index}.luau")),
            out.join(format!("{index}.rgba")),
        );
        fs::write(
            &module,
            luau_svg::luau::module("fidelity", &[("drawing".to_owned(), drawing)]),
        )?;
        jobs.push(serde_json::json!({ "module": module, "width": size.0, "height": size.1, "out": pixels }));
        drawn.push((name, source, size, module, pixels));
    }
    let list = out.join("jobs.json");
    fs::write(&list, serde_json::to_string(&jobs)?)?;
    let lune = process::Command::new("lune")
        .args(["run", "runtime/tests/draw"])
        .arg(&list)
        .output()?;
    if !lune.status.success() {
        return Err(String::from_utf8_lossy(&lune.stderr).into());
    }

    let mut all = Vec::new();
    for (name, source, size, module, pixels) in drawn {
        let ours = premultiplied(fs::read(&pixels)?, size).ok_or("a picture has the wrong size")?;
        let (plain, fine) = (theirs(&source, size, 1)?, theirs(&source, size, FINER)?);
        all.push(Compared {
            name,
            wrong: wrong_in(&ours, [&plain, &fine]),
            ours,
            theirs: fine,
        });
        fs::remove_file(module)?;
        fs::remove_file(pixels)?;
    }
    let count = all.len();
    all.retain(|one| one.wrong as f32 > WRONG * longest / 100.0);
    all.sort_by_key(|one| std::cmp::Reverse(one.wrong));
    for one in &all {
        println!("✗ {}: {} pixels differ", one.name, one.wrong);
    }
    println!(
        "{} of {count} look the same, {refused} can't be drawn; {:.2} ms each at {longest} pixels",
        count - all.len(),
        String::from_utf8_lossy(&lune.stdout)
            .trim()
            .parse::<f64>()?
            * 1000.0
            / count.max(1) as f64,
    );
    let is_same = all.is_empty();
    all.truncate(SHOWN);
    if let Some(sheet) = sheet(&all).filter(|_| !is_same) {
        let file = out.join("differ.png");
        sheet.save_png(&file)?;
        println!("ours at the left, resvg's at the right: {}", file.display());
    }
    Ok(is_same)
}

fn main() -> process::ExitCode {
    match run() {
        Ok(true) => process::ExitCode::SUCCESS,
        Ok(false) => process::ExitCode::FAILURE,
        Err(problem) => {
            eprintln!("{problem}");
            process::ExitCode::from(2)
        }
    }
}
