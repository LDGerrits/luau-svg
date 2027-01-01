use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use tempfile::TempDir;

/// A folder of its own, to run luau-svg in.
struct Game(TempDir);

struct Ran {
    code: i32,
    said: String,
    complained: String,
}

fn svg(path: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}"/></svg>"#
    )
}

const CONFIG: &str = "[[drawings]]\ninput = \"icons/*.svg\"\noutput = \"src/icons.luau\"\n";

impl Game {
    fn new(files: &[(&str, &str)]) -> Game {
        let game = Game(tempfile::tempdir().unwrap());
        for (path, text) in files {
            game.write(path, text);
        }
        game
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn write(&self, path: &str, text: &str) {
        fs::create_dir_all(self.at(path).parent().unwrap()).unwrap();
        fs::write(self.at(path), text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.at(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    fn command(&self, arguments: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_luau-svg"));
        command
            .current_dir(self.0.path())
            .args(arguments.split_whitespace());
        command
    }

    fn run(&self, arguments: &str) -> Ran {
        ran(self.command(arguments))
    }
}

fn ran(mut command: Command) -> Ran {
    let output = command.output().unwrap();
    Ran {
        code: output.status.code().unwrap(),
        said: String::from_utf8(output.stdout).unwrap(),
        complained: String::from_utf8(output.stderr).unwrap(),
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = (fs::read_dir(folder).unwrap())
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_config_is_found_from_a_folder_in_it() {
    let game = Game::new(&[
        ("luau-svg.toml", CONFIG),
        ("icons/swim-left.svg", &svg("M0 0h1v1z")),
        ("icons/end.svg", &svg("M0 0h2v2z")),
        ("src/deep/other.txt", ""),
    ]);
    let mut command = game.command("");
    command.current_dir(game.at("src/deep"));
    let ran = ran(command);
    assert_eq!((ran.code, ran.complained.as_str()), (0, ""));
    assert_eq!(ran.said, "src/icons.luau: wrote 2 drawings\n");

    let text = game.read("src/icons.luau");
    assert!(text.contains("from icons/*.svg."));
    assert!(text.contains("\tswimLeft = {") && text.contains("\t[\"end\"] = {"));
    // Nothing that it wrote on the way is left.
    assert_eq!(names_in(&game.at("src")), ["deep", "icons.luau"]);
}

#[test]
fn init_writes_a_config_that_works() {
    let game = Game::new(&[]);
    assert!(game.run("").complained.contains("luau-svg init"));
    assert_eq!(game.run("init").code, 0);
    assert!(game.run("").complained.contains("assets/icons/*.svg"));
    game.write("assets/icons/a.svg", &svg("M0 0h1v1z"));
    assert_eq!(
        game.run("").said,
        "src/shared/icons.luau: wrote 1 drawing\n"
    );
    let again = game.run("init");
    assert_eq!((again.code, again.said.as_str()), (2, ""));
}

#[test]
fn init_goes_by_what_is_there() {
    let game = Game::new(&[
        ("package.json", r#"{"devDependencies":{"roblox-ts":"3"}}"#),
        ("art/a.svg", &svg("M0 0h1v1z")),
        ("node_modules/other/b.svg", &svg("M0 0h1v1z")),
    ]);
    assert_eq!(game.run("init").code, 0);
    assert_eq!(
        game.run("").said,
        "src/shared/icons.luau: wrote 1 drawing\n"
    );
    assert!(game.at("src/shared/icons.d.ts").is_file());
}

#[test]
fn what_did_not_change_is_not_written_again() {
    let game = Game::new(&[
        ("luau-svg.toml", CONFIG),
        ("icons/a.svg", &svg("M0 0h1v1z")),
    ]);
    game.run("");
    let when = || {
        fs::metadata(game.at("src/icons.luau"))
            .unwrap()
            .modified()
            .unwrap()
    };
    let before = when();
    thread::sleep(Duration::from_millis(20));
    assert_eq!(game.run("").said, "everything is up to date\n");
    assert_eq!(when(), before);
}

#[test]
fn each_folder_can_have_a_module_of_its_own() {
    let game = Game::new(&[
        (
            "luau-svg.toml",
            "names = \"pascal\"\n[[drawings]]\ninput = \"src/**/icons/*.svg\"\noutput = \"{dir}/../icons.luau\"\n",
        ),
        ("src/shop/icons/coin-bag.svg", &svg("M0 0h1v1z")),
        ("src/pets/wild/icons/paw.svg", &svg("M0 0h1v1z")),
        ("src/pets/wild/icons/tail.svg", &svg("M0 0h1v1z")),
    ]);
    let ran = game.run("");
    assert_eq!(
        ran.said,
        "src/pets/wild/icons.luau: wrote 2 drawings\nsrc/shop/icons.luau: wrote 1 drawing\n"
    );
    let shop = game.read("src/shop/icons.luau");
    assert!(
        shop.contains("from src/shop/icons/*.svg.")
            && shop.contains("CoinBag")
            && !shop.contains("Paw")
    );
}

#[test]
fn roblox_ts_gets_types_beside_the_module() {
    let config = "language = \"roblox-ts\"\n[[drawings]]\ninput = \"icons/*.svg\"\noutput = \"src/icons.luau\"\n[[drawings]]\ninput = \"icons/*.svg\"\noutput = \"all/init.luau\"\n";
    let game = Game::new(&[
        ("luau-svg.toml", config),
        ("icons/a.svg", &svg("M0 0h1v1z")),
    ]);
    assert_eq!(game.run("").code, 0);
    assert!(
        game.read("src/icons.d.ts")
            .contains("readonly a: Drawing<never>;")
    );
    assert_eq!(names_in(&game.at("all")), ["index.d.ts", "init.luau"]);

    fs::remove_file(game.at("src/icons.d.ts")).unwrap();
    assert_eq!(
        game.run("--check").complained,
        "src/icons.d.ts is out of date: run luau-svg\n"
    );
}

#[test]
fn what_someone_else_wrote_stays() {
    let game = Game::new(&[
        ("icons/a.svg", &svg("M0 0h1v1z")),
        ("src/main.luau", "return 1\n"),
        ("src/types.d.ts", "export {};\n"),
        ("src/empty.luau", ""),
    ]);
    for output in ["src/main.luau", "src/types.luau"] {
        let ran = game.run(&format!("icons/*.svg -o {output} --language roblox-ts"));
        assert_eq!((ran.code, ran.said.as_str()), (1, ""));
        assert!(ran.complained.contains("luau-svg didn't write this file"));
    }
    assert_eq!(game.read("src/main.luau"), "return 1\n");
    assert_eq!(game.read("src/types.d.ts"), "export {};\n");
    assert_eq!(
        names_in(&game.at("src")),
        ["empty.luau", "main.luau", "types.d.ts"]
    );
    assert_eq!(game.run("icons/*.svg -o src/empty.luau").code, 0);
}

#[test]
fn a_module_without_drawings_is_told_of() {
    for (output, first, second) in [
        (
            "{dir}/../icons.luau",
            "src/a/icons.luau",
            "src/b/icons.luau",
        ),
        (
            "{dir}/init.luau",
            "src/a/icons/init.luau",
            "src/b/icons/init.luau",
        ),
        (
            "out/{dir}.luau",
            "out/src/a/icons.luau",
            "out/src/b/icons.luau",
        ),
    ] {
        for input in ["src/**/icons/*.svg", "src/**/*.svg"] {
            let config = format!("[[drawings]]\ninput = \"{input}\"\noutput = \"{output}\"\n");
            let game = Game::new(&[
                ("luau-svg.toml", &config),
                ("src/a/icons/a.svg", &svg("M0 0h1v1z")),
                ("src/b/icons/b.svg", &svg("M0 0h1v1z")),
                ("src/c/icons.luau", "return {}\n"),
            ]);
            assert_eq!(game.run("").complained, "");
            assert!(game.at(first).is_file());
            assert_eq!(game.run("--check").code, 0);

            fs::remove_file(game.at("src/b/icons/b.svg")).unwrap();
            let told = format!("{second}: luau-svg writes it no more, so delete it\n");
            let ran = game.run("");
            assert_eq!((ran.code, &ran.complained), (0, &told), "{input} {output}");
            let ran = game.run("--check");
            assert_eq!((ran.code, &ran.complained), (1, &told), "{input} {output}");
        }
    }
}

#[test]
fn a_folder_or_a_single_table_says_how_to_write_it() {
    let game = Game::new(&[
        ("luau-svg.toml", &CONFIG.replace("/*.svg", "")),
        ("icons/a.svg", &svg("M0 0h1v1z")),
    ]);
    assert!(game.run("").complained.contains("write icons/*.svg"));
    game.write(
        "luau-svg.toml",
        &CONFIG.replace("[[drawings]]", "[drawings]"),
    );
    assert!(game.run("").complained.contains("write [[drawings]]"));
}

#[test]
fn files_may_end_in_capitals() {
    let game = Game::new(&[
        ("luau-svg.toml", CONFIG),
        ("icons/a.svg", &svg("M0 0h1v1z")),
        ("icons/Big.SVG", &svg("M0 0h1v1z")),
    ]);
    assert_eq!(game.run("").said, "src/icons.luau: wrote 2 drawings\n");
}

#[test]
fn a_colour_that_no_drawing_has_is_told_of() {
    let config = CONFIG.to_owned() + "current_color = \"#ff0000\"\n";
    let game = Game::new(&[
        ("luau-svg.toml", &config),
        ("icons/a.svg", &svg("M0 0h1v1z")),
    ]);
    let ran = game.run("");
    assert_eq!(ran.code, 0);
    assert!(ran.complained.contains("no drawing has the colour #ff0000"));
}

#[test]
fn types_are_told_of_when_the_language_is_luau_after_all() {
    let typed = format!("language = \"roblox-ts\"\n{CONFIG}");
    let game = Game::new(&[
        ("luau-svg.toml", &typed),
        ("icons/a.svg", &svg("M0 0h1v1z")),
    ]);
    assert_eq!(game.run("").complained, "");
    game.write("luau-svg.toml", CONFIG);
    let told = "src/icons.d.ts: luau-svg writes it no more, so delete it\n";
    assert_eq!(game.run("").complained, told);
    assert_eq!(game.run("--check").code, 1);
}

#[cfg(unix)]
#[test]
fn links_are_followed_and_not_in_circles() {
    use std::os::unix::fs::symlink;

    let config = "[[drawings]]\ninput = \"src/**/icons/*.svg\"\noutput = \"src/icons.luau\"\n";
    let game = Game::new(&[
        ("luau-svg.toml", config),
        ("src/x/icons/a.svg", &svg("M0 0h1v1z")),
        ("src/y/other.txt", ""),
        ("shared/icons/b.svg", &svg("M0 0h1v1z")),
    ]);
    symlink("..", game.at("src/x/up")).unwrap();
    symlink("../y", game.at("src/x/y")).unwrap();
    symlink("../x", game.at("src/y/x")).unwrap();
    symlink("../shared", game.at("src/shared")).unwrap();
    game.write("luau-svg.toml", &config.replace("src/**", "src/s*"));
    assert_eq!(game.run("").said, "src/icons.luau: wrote 1 drawing\n");

    let watching = Watching::new(&game, "--watch");
    watching.until("watching");
    thread::sleep(Duration::from_millis(500));
    game.write("shared/icons/b.svg", &svg("M0 0h2v2z"));
    watching.until("wrote 1 drawing");
    drop(watching);

    // By way of the links there are more ways to the same file, but there's an end to them.
    game.write(
        "luau-svg.toml",
        &config.replace("\"src/icons.luau", "\"{dir}/../icons.luau"),
    );
    let ran = game.run("");
    assert_eq!(ran.code, 0, "{}", ran.complained);
}

#[test]
fn types_without_their_module_are_told_of() {
    let game = Game::new(&[
        (
            "luau-svg.toml",
            "language = \"roblox-ts\"\n[[drawings]]\ninput = \"src/**/*.svg\"\noutput = \"{dir}/init.luau\"\n",
        ),
        ("src/a/a.svg", &svg("M0 0h1v1z")),
        ("src/b/b.svg", &svg("M0 0h1v1z")),
        ("src/c/index.d.ts", "export {};\n"),
    ]);
    assert_eq!(game.run("").complained, "");
    fs::remove_file(game.at("src/b/b.svg")).unwrap();
    let told = |file: &str| format!("src/b/{file}: luau-svg writes it no more, so delete it\n");
    let both = told("index.d.ts") + &told("init.luau");
    assert_eq!(game.run("--check").complained, both);
    fs::remove_file(game.at("src/b/init.luau")).unwrap();
    assert_eq!(game.run("--check").complained, told("index.d.ts"));
}

#[test]
fn files_can_be_named_without_a_config() {
    let game = Game::new(&[
        ("icons/a.svg", &svg("M0 0h1v1z")),
        ("icons/b.svg", &svg("M0 0h1v1z")),
    ]);
    // As a shell on Windows passes it, and as one elsewhere does.
    for input in ["icons/*.svg", "icons/a.svg icons/b.svg", "./icons/*.svg"] {
        let _ = fs::remove_file(game.at("out/icons.luau"));
        assert_eq!(
            game.run(&format!("{input} -o out/icons.luau")).said,
            "out/icons.luau: wrote 2 drawings\n"
        );
        assert!(game.read("out/icons.luau").contains("from icons/*.svg."));
    }
}

#[test]
fn check_fails_on_what_is_out_of_date_and_writes_nothing() {
    let game = Game::new(&[
        ("luau-svg.toml", CONFIG),
        ("icons/a.svg", &svg("M0 0h1v1z")),
    ]);
    let ran = game.run("--check");
    assert_eq!(
        (ran.code, ran.complained.as_str()),
        (1, "src/icons.luau is out of date: run luau-svg\n")
    );
    assert!(!game.at("src").exists());

    game.run("");
    assert_eq!(game.run("--check").code, 0);

    let windows = game.read("src/icons.luau").replace('\n', "\r\n");
    game.write("src/icons.luau", &windows);
    assert_eq!(game.run("--check").code, 0);

    game.write("icons/a.svg", &svg("M0 0h2v2z"));
    assert_eq!(game.run("--check").code, 1);
    assert_eq!(game.read("src/icons.luau"), windows);
}

#[test]
fn all_mistakes_are_told_at_once() {
    let game = Game::new(&[
        (
            "luau-svg.toml",
            &format!("{CONFIG}[[drawings]]\ninput = \"good/*.svg\"\noutput = \"src/good.luau\"\n"),
        ),
        (
            "icons/a.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 9 9\">\n<image href=\"a.png\"/>\n</svg>",
        ),
        ("icons/b.svg", &svg("M0 0 oops")),
        ("icons/c.svg", "<svg"),
        ("icons/swim-left.svg", &svg("M0 0h1v1z")),
        ("icons/swim_left.svg", &svg("M0 0h1v1z")),
        ("good/a.svg", &svg("M0 0h1v1z")),
    ]);
    let ran = game.run("");
    assert_eq!(ran.code, 1);
    let begins: Vec<&str> = ran
        .complained
        .lines()
        .map(|line| line.split(": ").next().unwrap())
        .collect();
    assert_eq!(
        begins,
        [
            "icons/a.svg:2",
            "icons/b.svg:1",
            "icons/c.svg:1",
            "icons/swim_left.svg"
        ],
        "{}",
        ran.complained
    );
    assert!(
        ran.complained
            .contains("it would be called swimLeft, as icons/swim-left.svg")
    );
    assert!(!game.at("src/icons.luau").exists());
    assert!(game.at("src/good.luau").exists());
}

#[test]
fn a_mistake_in_how_it_is_called_is_another_code() {
    let game = Game::new(&[("icons/a.svg", &svg("M0 0h1v1z"))]);
    for (arguments, expected) in [
        ("", "there's no luau-svg.toml here"),
        ("icons/*.svg", "Add -o"),
        (
            "none/*.svg -o a.luau",
            "none/*.svg: there are no such files",
        ),
        ("icons/*.svg -o a.txt", "has to end in .luau"),
        ("icons/*.svg -o {name}.luau", "only {dir}"),
        (
            "icons/*.svg -o a.luau --language lua",
            "expected `luau` or `roblox-ts`",
        ),
        ("--colour", "there's no --colour"),
        ("--check --watch", "don't go together"),
        ("--config gone.toml", "gone.toml"),
        (
            "icons/*.svg -o a.luau --font icons/a.svg",
            "icons/a.svg: it's no .ttf",
        ),
    ] {
        let ran = game.run(arguments);
        assert_eq!(ran.code, 2, "{arguments}");
        assert!(
            ran.complained.contains(expected),
            "{arguments}: {}",
            ran.complained
        );
    }
    for (config, expected) in [
        ("drawings = 3", "luau-svg.toml"),
        (
            "fnots = []\n[[drawings]]\ninput = \"a\"\noutput = \"b.luau\"",
            "fnots",
        ),
        (
            "names = \"kebab\"\n[[drawings]]\ninput = \"a\"\noutput = \"b.luau\"",
            "kebab",
        ),
        ("", "drawings"),
    ] {
        game.write("luau-svg.toml", config);
        let ran = game.run("");
        assert_eq!(ran.code, 2, "{config}");
        assert!(
            ran.complained.contains(expected),
            "{config}: {}",
            ran.complained
        );
    }
}

#[test]
fn text_is_drawn_in_the_fonts_of_the_config() {
    let game = Game::new(&[
        (
            "luau-svg.toml",
            &format!("fonts = [\"fonts/*.ttf\"]\n{CONFIG}"),
        ),
        (
            "icons/a.svg",
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><text y="10" font-size="10" font-family="Boxes" text-rendering="optimizeSpeed">A</text></svg>"#,
        ),
        ("fonts/readme.txt", ""),
    ]);
    assert_eq!(game.run("").code, 2);
    fs::write(
        game.at("fonts/boxes.ttf"),
        include_bytes!("fonts/boxes.ttf"),
    )
    .unwrap();
    assert_eq!(game.run("").complained, "");
    let written = game.read("src/icons.luau");
    assert!(written.contains("M0 10V0H5V10Z") && !written.contains("shapeRendering ="));
}

/// luau-svg as it stays and watches, until this is dropped.
struct Watching {
    child: Child,
    lines: Receiver<String>,
}

impl Watching {
    fn new(game: &Game, arguments: &str) -> Watching {
        let mut child = game
            .command(arguments)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (to, lines) = channel();
        let outs: [Box<dyn std::io::Read + Send>; 2] = [
            Box::new(child.stdout.take().unwrap()),
            Box::new(child.stderr.take().unwrap()),
        ];
        for out in outs {
            let to = to.clone();
            thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    let _ = to.send(line);
                }
            });
        }
        Watching { child, lines }
    }

    fn until(&self, expected: &str) {
        let mut met = Vec::new();
        while let Ok(line) = self.lines.recv_timeout(Duration::from_secs(20)) {
            if line.contains(expected) {
                return;
            }
            met.push(line);
        }
        panic!("it never said {expected:?}, but {met:?}");
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn watches(more: &str) {
    let game = Game::new(&[
        ("luau-svg.toml", CONFIG),
        ("icons/a.svg", &svg("M0 0h1v1z")),
    ]);
    let watching = Watching::new(&game, &format!("--watch {more}"));
    watching.until("wrote 1 drawing");

    game.write("icons/a.svg", &svg("M0 0h2v2z"));
    watching.until("wrote 1 drawing");
    assert!(game.read("src/icons.luau").contains("M0 0H2V2Z"));

    game.write("icons/b.svg", &svg("M0 0h3v3z"));
    watching.until("wrote 2 drawings");

    game.write("icons/b.svg", "<svg");
    watching.until("icons/b.svg:1: ");

    // As an editor saves, which writes another file and has it take the place of the first.
    game.write("icons/b.svg~", &svg("M0 0h4v4z"));
    fs::rename(game.at("icons/b.svg~"), game.at("icons/b.svg")).unwrap();
    watching.until("wrote 2 drawings");
    assert!(game.read("src/icons.luau").contains("M0 0H4V4Z"));

    fs::remove_file(game.at("icons/b.svg")).unwrap();
    watching.until("wrote 1 drawing");

    game.write("icons/a.svg", "<svg");
    watching.until("icons/a.svg");
    game.write("icons/a.svg", &svg("M0 0h2v2z"));
    watching.until("everything is up to date");

    game.write("luau-svg.toml", "drawings = 3");
    watching.until("luau-svg.toml: ");
    game.write("luau-svg.toml", &CONFIG.replace("src/", "other/"));
    watching.until("other/icons.luau: wrote 1 drawing");
}

#[test]
fn watch_writes_again_after_each_change() {
    watches("");
}

#[test]
fn watch_can_look_for_itself() {
    watches("--poll");
}

/// Answers as Iconify does, with a set that's free to use and one that asks for something.
fn iconify() -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let asked = lines.next().unwrap().unwrap();
            while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
            let set = |id: &str, name: &str, license: &str| {
                format!(
                    r#"{{"{id}":{{"name":"{name}","author":{{"name":"The {name} Makers"}},"license":{{"title":"{license}","spdx":"{license}","url":"https://example.com/{id}"}}}}}}"#
                )
            };
            let found = match asked.split(' ').nth(1).unwrap() {
                "/collections?prefixes=free" => Some(set("free", "Free", "MIT")),
                "/collections?prefixes=owed" => Some(set("owed", "Owed", "CC-BY-4.0")),
                "/collections?prefixes=none" => Some("{}".to_owned()),
                "/collection?prefix=free" => Some(
                    r#"{"prefix":"free","uncategorized":["heart","moon"],"aliases":{"heart-off":"heart"}}"#
                        .to_owned(),
                ),
                "/free/heart.svg" | "/owed/heart.svg" | "/owed/star.svg" => {
                    Some(svg("M0 0h1v1z"))
                }
                "/free/photo.svg" => Some(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2"><image width="2" height="2"/></svg>"#
                        .to_owned(),
                ),
                _ => None,
            };
            let status = if found.is_some() {
                "200 OK"
            } else {
                "404 Not Found"
            };
            let text = found.unwrap_or_default();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            )
            .unwrap();
        }
    });
    address
}

#[test]
fn icons_are_fetched_with_their_licence() {
    let game = Game::new(&[("luau-svg.toml", CONFIG)]);
    let address = iconify();
    let add = |icons: &str| {
        let mut command = game.command(&format!("add {icons}"));
        command.env("ICONIFY_API", &address);
        ran(command)
    };

    let first = add("free:heart owed:star");
    assert_eq!(first.code, 0);
    assert_eq!(
        first.said,
        "icons/heart.svg: heart, from Free by The Free Makers, MIT\n\
         icons/star.svg: star, from Owed by The Owed Makers, CC-BY-4.0\n\
         src/icons.luau: wrote 2 drawings\n"
    );
    assert_eq!(
        first.complained,
        "Owed: with CC-BY-4.0, your game has to say that they're by The Owed Makers. https://example.com/owed\n"
    );
    let heart = game.read("icons/heart.svg");
    assert!(heart.starts_with(
        "<!-- free:heart, from Free by The Free Makers, MIT. https://example.com/free -->\n<svg"
    ));

    let other = add("owed:heart");
    assert_eq!(other.code, 0);
    assert!(
        other
            .said
            .starts_with("icons/owed-heart.svg: owedHeart, from Owed"),
        "{}",
        other.said
    );
    assert_eq!(add("owed:heart").code, 0);
    game.write(
        "icons/star.svg",
        &game.read("icons/star.svg").replace("1z", "2z"),
    );

    let wrong = add("owed:star free:photo free:nope none:heart ../icons:heart");
    assert_eq!(wrong.code, 1);
    let problems: Vec<&str> = wrong.complained.lines().collect();
    assert_eq!(problems.len(), 5, "{}", wrong.complained);
    for (problem, what) in problems.iter().zip([
        "icons/star.svg is this icon",
        "can't be drawn",
        "no icon called nope",
        "no set called none",
        "such as lucide:heart",
    ]) {
        assert!(problem.contains(what), "{problem}");
    }
    assert_eq!(game.read("icons/heart.svg"), heart);
    let near = add("free:hart").complained;
    assert!(near.contains("Did you mean free:heart? "), "{near}");
    assert_eq!(
        names_in(&game.at("icons")),
        ["heart.svg", "owed-heart.svg", "star.svg"]
    );
    assert_eq!(add("free:heart").code, 0);

    fs::remove_file(game.at("icons/owed-heart.svg")).unwrap();
    game.write("icons/owed-heart.svg", &svg("M0 0h3v1z"));
    let full = add("owed:heart");
    assert!(
        full.complained.contains("heart.svg and owed-heart.svg"),
        "{}",
        full.complained
    );
}

#[test]
fn icons_need_one_place_to_go_to() {
    let two =
        format!("{CONFIG}[[drawings]]\ninput = \"other/*.svg\"\noutput = \"src/other.luau\"\n");
    let game = Game::new(&[("luau-svg.toml", &two), ("icons/a.svg", &svg("M0 0h1v1z"))]);
    let address = iconify();
    let add = |arguments: &str| {
        let mut command = game.command(&format!("add free:heart {arguments}"));
        command.env("ICONIFY_API", &address);
        ran(command)
    };
    let ran = add("");
    assert_eq!(ran.code, 2);
    assert!(ran.complained.contains("--to"), "{}", ran.complained);
    assert_eq!(add(&format!("--to {}", game.at("other").display())).code, 0);
    assert_eq!(add("--to other/").code, 0);
    assert_eq!(names_in(&game.at("other")), ["heart.svg"]);
    let ran = add("--to otter");
    assert_eq!(ran.code, 1);
    assert!(
        ran.complained.contains("in no module"),
        "{}",
        ran.complained
    );
}

#[test]
fn a_colour_can_become_the_one_that_the_game_gives() {
    let config = CONFIG.to_owned() + "current_color = \"#000\"\n";
    let game = Game::new(&[
        ("luau-svg.toml", &config),
        (
            "icons/a.svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9">
                <mask id="m"><path fill="white" d="M0 0h9v9z"/><path d="M0 0h2v2z"/></mask>
                <linearGradient id="g"><stop stop-color="black"/><stop offset="1" stop-color="red"/></linearGradient>
                <path mask="url(#m)" d="M0 0h9v9z"/>
                <path fill="url(#g)" stroke="#000000" d="M0 0h3v3z"/>
            </svg>"##,
        ),
    ]);
    assert_eq!(game.run("").code, 0);
    let text = game.read("src/icons.luau");
    let drawing = &text[text.find("return").unwrap()..];
    assert_eq!(text.matches("= \"currentColor\"").count(), 3, "{text}");
    // Only the one in the mask, where a colour says how much shows.
    assert_eq!(text.matches("\"000000\"").count(), 1, "{drawing}");

    game.write(
        "luau-svg.toml",
        &(CONFIG.to_owned() + "current_color = \"blak\"\n"),
    );
    assert!(game.run("").complained.contains("blak is no colour"));
    game.write(
        "luau-svg.toml",
        &(CONFIG.to_owned() + "current_color = \"transparent\"\n"),
    );
    assert!(game.run("").complained.contains("transparent is no colour"));
}
