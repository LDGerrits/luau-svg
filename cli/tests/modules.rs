use std::fs;
use std::path::Path;

use luau_svg::{Drawing, Names, Options, compile, luau, roblox_ts};

fn drawing(inside: &str) -> Drawing {
    let svg =
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{inside}</svg>"#);
    compile(&svg, &Options::default()).unwrap()
}

/// What a module has after its types.
fn written(drawings: &[(&str, &str)]) -> String {
    let drawings: Vec<(String, Drawing)> = (drawings.iter())
        .map(|(name, inside)| ((*name).to_owned(), drawing(inside)))
        .collect();
    let text = luau::module("icons/*.svg", &drawings);
    let begin = text.find("\nlocal ").or(text.find("\nreturn ")).unwrap();
    text[begin + 1..].to_owned()
}

#[test]
fn a_module_says_what_it_is_from() {
    let text = luau::module("icons/*.svg", &[]);
    assert!(text.starts_with(
        "--!strict\n-- Written by luau-svg from icons/*.svg. Change those, not this.\n"
    ));
}

#[test]
fn a_module_has_the_types_of_the_runtime() {
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("../runtime/src/types.luau");
    let whole = fs::read_to_string(runtime).unwrap().replace("\r\n", "\n");
    let (data, _) = whole.split_once("export type Outline").unwrap();
    let is_code = |line: &&str| !line.trim_start().starts_with("--");
    let types: String = data
        .lines()
        .filter(is_code)
        .map(|line| format!("{line}\n"))
        .collect();
    let text = luau::module("icons/*.svg", &[]);
    assert!(
        text.contains(types.trim()),
        "copy these to cli/src/types.luau:\n{}",
        types.trim()
    );
}

#[test]
fn a_module_has_a_line_for_each_shape() {
    let text = written(&[(
        "cat",
        r##"<path id="ear" fill="#ff8800" d="M0 0h9v9z"/>
        <path fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-dasharray="1 2" d="M0 0h9"/>
        <g opacity=".5"><path d="M0 0h1v1z"/><path fill-rule="evenodd" d="M4 0l2 7-5-4h6l-5 4z"/></g>"##,
    )]);
    assert_eq!(
        text,
        r#"return table.freeze({
	cat = {
		width = 24,
		height = 24,
		shapes = {
			{ id = "ear", d = "M0 0H9V9Z", fill = Color3.fromHex("FF8800") },
			{ d = "M0 0H9", stroke = "currentColor", strokeWidth = 1.5, strokeLinecap = "round", strokeDasharray = { 1, 2 } },
			{
				opacity = 0.5,
				shapes = {
					{ d = "M0 0H1V1Z", fill = Color3.fromHex("000000") },
					{ d = "M4 0L6 7L1 3H7L2 7Z", fill = Color3.fromHex("000000"), fillRule = "evenodd" },
				},
			},
		},
	} :: Drawing,
})
"#
    );
}

#[test]
fn a_module_has_what_is_done_to_a_group() {
    let text = written(&[(
        "cat",
        r#"<filter id="f" x="-9" y="-9" width="40" height="40" filterUnits="userSpaceOnUse"><feGaussianBlur stdDeviation="1 2"/></filter>
        <filter id="s" x="-9" y="-9" width="40" height="40" filterUnits="userSpaceOnUse"><feMorphology operator="dilate" radius="1"/></filter>
        <g filter="url(#f)"><path fill="red" d="M0 0h9v9z" shape-rendering="crispEdges"/><path fill="blue" d="M0 0h9v9z"/></g>
        <path fill="red" d="M0 0h9v9z" transform="matrix(.8 .6 -.6 .8 0 0)" filter="url(#s)"/>"#,
    )]);
    let (_, shapes) = text.split_once("shapes = {\n").unwrap();
    assert_eq!(
        shapes,
        r#"			{
				blur = Vector2.new(1, 2),
				colorInterpolationFilters = "linearRGB",
				shapes = {
					{ d = "M0 0H9V9Z", fill = Color3.fromHex("FF0000"), shapeRendering = "crispEdges" },
					{ d = "M0 0H9V9Z", fill = Color3.fromHex("0000FF") },
				},
			},
			{
				transform = { 0.8, 0.6, -0.6, 0.8, 0, 0 },
				shapes = {
					{
						spread = 1,
						shapes = {
							{ d = "M0 0H9V9Z", fill = Color3.fromHex("FF0000") },
						},
					},
				},
			},
		},
	} :: Drawing,
})
"#
    );
}

const GRADIENT: &str = r#"<linearGradient id="g" gradientUnits="userSpaceOnUse" x2="9"><stop stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient>"#;

#[test]
fn a_gradient_that_is_used_twice_is_written_once() {
    let shape = r#"<path fill="url(#g)" d="M0 0h9v9z"/>"#;
    let once = format!("{GRADIENT}{shape}");
    assert_eq!(written(&[("one", &once)]).matches("linear").count(), 1);
    assert!(!written(&[("one", &once)]).contains("gradients"));

    let twice = format!("{GRADIENT}{shape}{shape}");
    let text = written(&[("end", &twice), ("other", &once)]);
    assert_eq!(text.matches("linear").count(), 1);
    assert!(text.contains("\tend_1 = { type = \"linear\""), "{text}");
    assert_eq!(text.matches("fill = gradients.end_1").count(), 3);
}

#[test]
fn any_name_works() {
    let path = r#"<path d="M0 0h1v1z"/>"#;
    let text = written(&[
        ("end", path),
        ("2fa", path),
        ("été", path),
        ("a\"b", path),
        ("type", path),
    ]);
    for key in [
        "[\"end\"] = {",
        "[\"2fa\"] = {",
        "[\"été\"] = {",
        r#"["a\"b"] = {"#,
        "\ttype = {",
    ] {
        assert!(text.contains(key), "{key} isn't in {text}");
    }
}

#[test]
fn roblox_ts_knows_the_ids() {
    let with_ids = r#"<g id="body"><path d="M0 0h1v1z"/><path id="left &quot;ear&quot;" d="M0 0h1v1z"/><path d="M0 0h2v1z"/></g>"#;
    let drawings = [
        ("cat".to_owned(), drawing(with_ids)),
        ("2fa".to_owned(), drawing(r#"<path d="M0 0h1v1z"/>"#)),
    ];
    assert_eq!(
        roblox_ts::types("icons/*.svg", &drawings),
        r#"// Written by luau-svg from icons/*.svg. Change those, not this.
import type { Drawing } from "@rbxts/luau-svg";

declare const drawings: {
	readonly cat: Drawing<"body" | "left \"ear\"">;
	readonly "2fa": Drawing<never>;
};
export = drawings;
"#
    );
}

#[test]
fn names_come_from_files() {
    for (file, camel, pascal, snake) in [
        ("swim-left", "swimLeft", "SwimLeft", "swim_left"),
        ("HTMLFile2", "htmlFile2", "HtmlFile2", "html_file2"),
        (
            "  Arrow left (1)",
            "arrowLeft1",
            "ArrowLeft1",
            "arrow_left_1",
        ),
        ("sort-1-0", "sort1_0", "Sort1_0", "sort_1_0"),
        ("sort-10", "sort10", "Sort10", "sort_10"),
        ("--", "--", "--", "--"),
    ] {
        let all =
            [Names::Camel, Names::Pascal, Names::Snake, Names::File].map(|names| names.of(file));
        assert_eq!(all, [camel, pascal, snake, file]);
    }
}
