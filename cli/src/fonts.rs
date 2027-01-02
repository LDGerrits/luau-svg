use std::sync::{Arc, Mutex};

use usvg::fontdb::{Database, Family, ID, Query, Source, Style, Weight};
use usvg::{Font, FontData, FontFamily, FontKey, FontResolver, FontStyle};

#[derive(Clone, Debug, Default)]
pub struct Fonts {
    faces: Arc<Database>,
}

impl Fonts {
    pub fn new(files: impl IntoIterator<Item = Vec<u8>>) -> Result<Fonts, usize> {
        let mut faces = Database::new();
        for (index, file) in files.into_iter().enumerate() {
            if faces
                .load_font_source(Source::Binary(Arc::new(file)))
                .is_empty()
            {
                return Err(index);
            }
        }
        Ok(Fonts {
            faces: Arc::new(faces),
        })
    }
}

#[derive(Default)]
pub struct Finder {
    fonts: Fonts,
    ids: Vec<ID>,
    missing: Mutex<Vec<String>>,
}

pub const NO_FAMILY: &str = "no family";

const BOLD: u16 = 600;

impl Finder {
    pub fn new(fonts: &Fonts) -> Finder {
        Finder {
            fonts: fonts.clone(),
            ids: fonts.faces.faces().map(|face| face.id).collect(),
            missing: Mutex::default(),
        }
    }

    pub fn missing(self) -> Vec<String> {
        self.missing.into_inner().unwrap_or_default()
    }

    fn miss(&self, problem: String) {
        if let Ok(mut missing) = self.missing.lock()
            && !missing.contains(&problem)
        {
            missing.push(problem);
        }
    }

    fn query(&self, families: &[Family], font: &Font) -> Option<ID> {
        self.fonts.faces.query(&Query {
            families,
            weight: Weight(font.weight()),
            stretch: font.stretch().into(),
            style: font.style().into(),
        })
    }

    fn key(&self, id: ID) -> Option<FontKey> {
        let index = self.ids.iter().position(|one| *one == id)?;
        Some(FontKey(index as u64))
    }

    fn id(&self, key: FontKey) -> Option<ID> {
        self.ids.get(usize::try_from(key.0).ok()?).copied()
    }
}

impl FontResolver for Finder {
    fn select_font(&self, font: &Font) -> Option<FontKey> {
        let id = self.query(&named(font), font);
        let Some(face) = id.and_then(|id| self.fonts.faces.face(id)) else {
            let families: Vec<String> = font.families().iter().map(FontFamily::to_string).collect();
            self.miss(if families.iter().any(|family| family.contains(NO_FAMILY)) {
                "there's text without a font-family: give it one that's among `fonts`, or turn it into paths".to_owned()
            } else {
                format!(
                    "there's text in {}, which isn't among `fonts`: add its file there, or turn the text into paths",
                    families.join(", ").replace('"', ""),
                )
            });
            return None;
        };
        // A browser would draw these by making the letters thicker or slanted itself.
        let style = match (font.weight() >= BOLD, font.style() != FontStyle::Normal) {
            (true, _) if face.weight.0 < BOLD => "bold",
            (_, true) if face.style == Style::Normal => "italic",
            _ => return self.key(face.id),
        };
        if !self
            .fonts
            .faces
            .with_face_data(face.id, is_variable)
            .unwrap_or(false)
        {
            self.miss(format!(
                "there's {style} text in {}, and no {style} font for it: add its file to `fonts`",
                face.families.first().map_or("a font", |(name, _)| name),
            ));
        }
        self.key(face.id)
    }

    fn select_fallback(&self, _: char, font: &Font, used: &[FontKey]) -> Option<FontKey> {
        (named(font).iter())
            .filter_map(|family| self.key(self.query(&[*family], font)?))
            .find(|key| !used.contains(key))
    }

    fn load(&self, key: FontKey) -> Option<FontData> {
        match self.fonts.faces.face_source(self.id(key)?)? {
            (Source::Binary(data), index) => Some(FontData { data, index }),
        }
    }
}

/// The families by name, as `sans-serif` is another font on each machine.
fn named(font: &Font) -> Vec<Family<'_>> {
    (font.families().iter())
        .filter_map(|family| match family {
            FontFamily::Named(name) => Some(Family::Name(name)),
            _ => None,
        })
        .collect()
}

fn is_variable(data: &[u8], index: u32) -> bool {
    let number = |at: usize, bytes: usize| -> Option<usize> {
        let bytes = data.get(at..at + bytes)?;
        Some(
            bytes
                .iter()
                .fold(0, |sum, byte| sum << 8 | usize::from(*byte)),
        )
    };
    let start = if data.starts_with(b"ttcf") {
        number(12 + 4 * index as usize, 4)
    } else {
        Some(0)
    };
    let Some((start, tables)) = start.and_then(|start| Some((start, number(start + 4, 2)?))) else {
        return false;
    };
    (0..tables).any(|table| {
        data.get(start + 12 + 16 * table..)
            .is_some_and(|at| at.starts_with(b"fvar"))
    })
}
