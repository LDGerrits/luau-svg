use serde::Deserialize;

/// How a drawing is called after its file.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Names {
    /// `arrowLeft`
    #[default]
    Camel,
    /// `ArrowLeft`
    Pascal,
    /// `arrow_left`
    Snake,
    /// As the file is called.
    File,
}

impl Names {
    /// `file` is without its extension.
    pub fn of(self, file: &str) -> String {
        let words = words(file);
        let large = |word: &str| {
            let mut letters = word.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            first.chain(letters).collect::<String>()
        };
        let name = match self {
            Names::Camel => match words.split_first() {
                Some((first, rest)) => joined(first.clone(), rest.iter().map(|word| large(word))),
                None => String::new(),
            },
            Names::Pascal => joined(String::new(), words.iter().map(|word| large(word))),
            Names::Snake => words.join("_"),
            Names::File => String::new(),
        };
        if name.is_empty() {
            file.to_owned()
        } else {
            name
        }
    }
}

/// `1-0` is `1_0`, as it isn't the same as `10`.
fn joined(first: String, rest: impl Iterator<Item = String>) -> String {
    let is_digit = |letter: Option<char>| letter.is_some_and(|letter| letter.is_ascii_digit());
    rest.fold(first, |name, word| {
        let between = if is_digit(name.chars().last()) && is_digit(word.chars().next()) {
            "_"
        } else {
            ""
        };
        name + between + &word
    })
}

/// In small letters. A word begins after anything that isn't a letter or a digit, and at a capital: `HTMLFile2` is
/// `html` and `file2`.
fn words(file: &str) -> Vec<String> {
    let letters: Vec<char> = file.chars().collect();
    let mut words = vec![String::new()];
    for (index, letter) in letters.iter().enumerate() {
        if !letter.is_alphanumeric() {
            words.push(String::new());
            continue;
        }
        let before = index.checked_sub(1).map(|before| letters[before]);
        let is_start = letter.is_uppercase()
            && (before.is_some_and(|before| !before.is_uppercase())
                || letters
                    .get(index + 1)
                    .is_some_and(|after| after.is_lowercase()));
        if is_start {
            words.push(String::new());
        }
        if let Some(word) = words.last_mut() {
            word.extend(letter.to_lowercase());
        }
    }
    words.retain(|word| !word.is_empty());
    words
}
