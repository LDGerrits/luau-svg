//! Writes the newer colours of CSS as usvg knows them, in sRGB. What sRGB doesn't have becomes the nearest, as on a screen
//! that doesn't show more.

use std::borrow::Cow;
use std::f64::consts::TAU;
use std::str::FromStr;

const KINDS: &[&str] = &["color", "rgb", "rgba", "oklab", "oklch"];

pub fn as_usvg_knows(svg: &str) -> Cow<'_, str> {
    let mut text = String::new();
    let mut from = 0;
    for (open, _) in svg.match_indices('(') {
        let is_letter = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
        let start = svg[..open].trim_end_matches(is_letter).len();
        let kind = svg[start..open].to_ascii_lowercase();
        // A colour between more brackets has to be one without: the reader of CSS stops at the first that closes.
        let is_inside = (svg[..start].rfind(['(', ')', ';']))
            .is_some_and(|at| svg[..=at].ends_with("drop-shadow("));
        if !KINDS.contains(&&*kind) && !(is_inside && matches!(&*kind, "hsl" | "hsla")) {
            continue;
        }
        let Some(end) = svg[open..].find(')').map(|length| open + length + 1) else {
            break;
        };
        let known = svgtypes::Color::from_str(&svg[start..end]).ok();
        let color = match known {
            Some(_) if !is_inside => continue,
            Some(color) => Some(color),
            None => read(&kind, &svg[open + 1..end - 1]),
        };
        if let Some(color) = color {
            text.push_str(&svg[from..start]);
            text.push_str(&written(color));
            from = end;
        }
    }
    if from == 0 {
        return svg.into();
    }
    text.push_str(&svg[from..]);
    text.into()
}

fn read(kind: &str, inside: &str) -> Option<svgtypes::Color> {
    let inside = inside.to_ascii_lowercase();
    let (parts, opacity) = match inside.split_once('/') {
        Some((parts, opacity)) => (parts, number(opacity.trim(), 1.0)?),
        None => (&*inside, 1.0),
    };
    let mut parts: Vec<&str> = parts
        .split([' ', ',', '\t', '\n', '\r'])
        .filter(|part| !part.is_empty())
        .collect();
    let space = if kind == "color" {
        (!parts.is_empty()).then(|| parts.remove(0))?
    } else {
        kind
    };
    let [a, b, c] = parts[..] else {
        return None;
    };
    let [red, green, blue] = match space {
        "rgb" | "rgba" => {
            let all = [number(a, 255.0)?, number(b, 255.0)?, number(c, 255.0)?];
            all.map(|part| part / 255.0)
        }
        "srgb" => [number(a, 1.0)?, number(b, 1.0)?, number(c, 1.0)?],
        "srgb-linear" => [number(a, 1.0)?, number(b, 1.0)?, number(c, 1.0)?].map(curved),
        "display-p3" => {
            let [r, g, b] = [number(a, 1.0)?, number(b, 1.0)?, number(c, 1.0)?].map(straight);
            [
                1.224_940_2 * r - 0.224_940_2 * g,
                -0.042_056_9 * r + 1.042_056_9 * g,
                -0.019_637_6 * r - 0.078_636_1 * g + 1.098_273_6 * b,
            ]
            .map(curved)
        }
        "oklab" => oklab(number(a, 1.0)?, number(b, 0.4)?, number(c, 0.4)?),
        "oklch" => {
            let (strong, turn) = (number(b, 0.4)?, angle(c)?);
            oklab(number(a, 1.0)?, strong * turn.cos(), strong * turn.sin())
        }
        _ => return None,
    }
    .map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
    Some(svgtypes::Color {
        red,
        green,
        blue,
        alpha: (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
    })
}

fn written(color: svgtypes::Color) -> String {
    let svgtypes::Color {
        red,
        green,
        blue,
        alpha,
    } = color;
    format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
}

/// `whole` is what 100% is.
fn number(text: &str, whole: f64) -> Option<f64> {
    let number = match text.strip_suffix('%') {
        _ if text == "none" => 0.0,
        Some(part) => part.parse::<f64>().ok()? / 100.0 * whole,
        None => text.parse().ok()?,
    };
    number.is_finite().then_some(number)
}

fn angle(text: &str) -> Option<f64> {
    let units = [("deg", 360.0), ("grad", 400.0), ("rad", TAU), ("turn", 1.0)];
    let (number_text, whole) = units
        .iter()
        .find_map(|(unit, whole)| Some((text.strip_suffix(unit)?, *whole)))
        .unwrap_or((text, 360.0));
    Some(number(number_text, 0.0)? / whole * TAU)
}

/// https://bottosson.github.io/posts/oklab
fn oklab(light: f64, a: f64, b: f64) -> [f64; 3] {
    let l = (light + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (light - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (light - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s,
    ]
    .map(curved)
}

/// From how much light there is to what sRGB writes for it.
pub fn curved(light: f64) -> f64 {
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

pub fn straight(part: f64) -> f64 {
    if part <= 0.040_45 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}
