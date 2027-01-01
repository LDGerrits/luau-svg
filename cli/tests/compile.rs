use luau_svg::{
    Cap, Color, Drawing, Error, Fonts, Group, Join, MaskType, Node, Options, Paint, Shadow, Shape,
    Spread, compile,
};

const BLACK: Paint = Paint::Color(Color::Rgb([0; 3]));
const WHITE: Paint = Paint::Color(Color::Rgb([255; 3]));
const RED: Paint = Paint::Color(Color::Rgb([255, 0, 0]));
const CURRENT: Paint = Paint::Color(Color::Current);

fn compiled(svg: &str) -> Result<Drawing, Error> {
    compile(svg, &Options::default())
}

/// The shapes of a drawing of 24 by 24 with this in it.
fn nodes(inside: &str) -> Vec<Node> {
    compiled(&framed(inside)).unwrap().shapes
}

fn framed(inside: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{inside}</svg>"#)
}

fn shapes(inside: &str) -> Vec<Shape> {
    nodes(inside).into_iter().map(shape).collect()
}

fn shape(node: Node) -> Shape {
    match node {
        Node::Shape(shape) => shape,
        Node::Group(group) => panic!("a group, and not a shape: {group:?}"),
    }
}

fn only(inside: &str) -> Shape {
    let [shape] = <[Shape; 1]>::try_from(shapes(inside)).unwrap();
    shape
}

fn only_group(inside: &str) -> Group {
    match nodes(inside).as_slice() {
        [Node::Group(group)] => group.clone(),
        other => panic!("not one group: {other:?}"),
    }
}

/// What's wrong with it, one a line.
fn mistakes(svg: &str) -> String {
    compiled(svg).unwrap_err().to_string()
}

fn refuses(inside: &str, expected: &str) {
    let said = mistakes(&framed(inside));
    assert!(said.contains(expected), "{said:?} doesn't say {expected:?}");
}

#[test]
fn the_newer_colours_of_css_are_drawn_in_srgb() {
    // What Chrome shows for each.
    for (color, [red, green, blue]) in [
        ("color(display-p3 0.85 0.5 0.3)", [0xE7, 0x7A, 0x3F]),
        ("color(display-p3 0 1 0)", [0, 0xFF, 0]),
        ("COLOR(srgb-linear 0.5 0.2 0.1)", [0xBC, 0x7C, 0x59]),
        ("oklch(0.7 0.15 30)", [0xED, 0x76, 0x65]),
        ("oklch(62.8% 0.2577 200deg)", [0, 0xAE, 0xC5]),
        ("oklab(0.5 -0.1 0.1)", [0x3C, 0x74, 0x0A]),
        ("rgb(200 100 50 / 100%)", [200, 100, 50]),
    ] {
        let fill = Some(Paint::Color(Color::Rgb([red, green, blue])));
        let path = format!(r#"<path d="M0 0h1v1z" fill="{color}"/>"#);
        assert_eq!(only(&path).fill, fill, "{color}");
        let figma = format!(r#"<path d="M0 0h1v1z" style="fill:#D9D9D9;fill:{color}"/>"#);
        assert_eq!(only(&figma).fill, fill, "{color}");
    }
    let half = only(r#"<path d="M0 0h1v1z" fill="rgb(255 0 0 / 50%)"/>"#);
    assert_eq!(
        (half.fill, (half.opacity * 100.0).round()),
        (Some(RED), 50.0)
    );
    refuses(
        "<path d=\"M0 0h1v1z\"/>\n<path d=\"M0 0h1v1z\" fill=\"lab(50% 40 59)\"/>",
        "line 2: fill: lab(50% 40 59) can't be read",
    );
}

#[test]
fn what_usvg_leaves_out_of_css_is_refused() {
    for (inside, expected) in [
        (
            r#"<path style="FILL:red" d="M0 0h1v1z"/>"#,
            "FILL can't be read",
        ),
        (
            r#"<path style="transform:rotate(20deg)" d="M0 0h1v1z"/>"#,
            "transform=\"rotate(20)\"",
        ),
        (
            r#"<path style="mask-mode:alpha" d="M0 0h1v1z"/>"#,
            "mask-mode: alpha",
        ),
        (
            r##"<linearGradient id="g" style="transform:rotate(45)"><stop/><stop offset="1" stop-color="red"/></linearGradient><path fill="url(#g)" d="M0 0h1v1z"/>"##,
            "gradientTransform",
        ),
        (
            r#"<text><tspan opacity=".5">a</tspan></text>"#,
            "fill-opacity",
        ),
        (
            r#"<text style="text-transform:uppercase">a</text>"#,
            "text-transform: uppercase",
        ),
        (r#"<text style="white-space:pre">a  b</text>"#, "xml:space"),
        (r#"<text style="direction:rtl">a</text>"#, "direction: rtl"),
        // Hidden where it stands, and shown from somewhere else.
        (
            r##"<g display="none"><path id="a" d="M0 0h1v1z"><animate/></path></g><use href="#a"/>"##,
            "can't move",
        ),
    ] {
        refuses(inside, expected);
    }
    // What an editor writes beside it changes nothing.
    only(
        r#"<path style="transform:none;direction:ltr;white-space:pre;text-transform:none" d="M0 0h1v1z"/>"#,
    );
    only(
        r#"<g display="none"><path id="a" d="M0 0h1v1z"><animate/></path></g><path id="ab" d="M0 0h1v1z"/>"#,
    );
}

mod size {
    use super::*;

    fn size(attributes: &str) -> (f64, f64, String) {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" {attributes}><path d="M10 20h5v5z"/></svg>"#
        );
        let drawing = compiled(&svg).unwrap();
        let path = shape(drawing.shapes[0].clone()).path;
        (drawing.width, drawing.height, path)
    }

    #[test]
    fn is_that_of_the_view_box_and_not_the_one_it_is_shown_at() {
        let expected = (24.0, 12.0, "M10 20H15V25Z".to_owned());
        assert_eq!(size(r#"viewBox="0 0 24 12""#), expected);
        assert_eq!(
            size(r#"width="1em" height="1em" viewBox="0 0 24 12""#),
            expected
        );
        assert_eq!(
            size(r#"viewBox="0 0 24 12" width="512" height="512""#),
            expected
        );
        assert_eq!(
            size(r#"viewBox="0 0 24 12" style="width:100%;height:2rem""#),
            expected
        );
    }

    #[test]
    fn begins_at_zero() {
        assert_eq!(
            size(r#"viewBox="10 20 24 24""#),
            (24.0, 24.0, "M0 0H5V5Z".to_owned())
        );
    }

    #[test]
    fn is_the_width_and_height_without_a_view_box() {
        assert_eq!(
            size(r#"width="30" height="40.5px""#),
            (30.0, 40.5, "M10 20H15V25Z".to_owned())
        );
    }

    #[test]
    fn has_to_be_there() {
        for attributes in ["", r#"width="100%" height="100%""#, r#"width="24""#] {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" {attributes}><path d="M0 0h1v1z"/></svg>"#
            );
            assert!(
                mistakes(&svg).contains("give its <svg> a viewBox"),
                "{attributes}"
            );
        }
    }
}

mod paths {
    use super::*;

    #[test]
    fn are_absolute_and_short() {
        let path = only(r#"<path d="m2 2 h4 v4 l-8-8 q1 1 2 0 c1,0 2,1 3,3 z m1 1 l.5.25"/>"#).path;
        assert_eq!(path, "M2 2H6V6L-2-2Q-1-1 0-2C1-2 2-1 3 1Z");
    }

    #[test]
    fn take_the_transforms_of_their_groups() {
        let path =
            only(r#"<g transform="translate(2 3)"><path transform="scale(2)" d="M1 1h2v2z"/></g>"#)
                .path;
        assert_eq!(path, "M4 5H8V9Z");
    }

    #[test]
    fn are_as_fine_as_a_ten_thousandth_of_the_drawing() {
        let path = |size: u32| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}"><path d="M0 0H1.23456789V2z"/></svg>"#
            );
            shape(compiled(&svg).unwrap().shapes[0].clone()).path
        };
        assert_eq!(path(1), "M0 0H1.2346V2Z");
        assert_eq!(path(24), "M0 0H1.235V2Z");
        assert_eq!(path(1000), "M0 0H1.2V2Z");
    }

    #[test]
    fn come_from_every_shape_and_from_use() {
        assert_eq!(
            only(r#"<rect x="1" y="2" width="3" height="4"/>"#).path,
            "M1 2H4V6H1Z"
        );
        assert_eq!(only(r#"<polygon points="0,0 4,0 4,4"/>"#).path, "M0 0H4V4Z");
        let used = r##"<defs><rect id="r" width="3" height="4"/></defs><use href="#r" x="5"/>"##;
        assert_eq!(only(used).path, "M5 0H8V4H5Z");
    }

    #[test]
    fn go_round_so_that_the_runtime_adds_them_up_right() {
        let path = |rule: &str, d: &str| {
            let shape = only(&format!("<path fill-rule=\"{rule}\" d=\"{d}\"/>"));
            assert!(!shape.even_odd || rule == "evenodd");
            (shape.path, shape.even_odd)
        };
        // Side by side, each its own way round: one turns.
        assert_eq!(
            path("nonzero", "M2 2H8V8H2ZM8 2V8H14V2Z"),
            ("M2 2H8V8H2ZM14 2V8H8V2Z".to_owned(), false)
        );
        // A hole by the even-odd rule goes the other way round.
        assert_eq!(
            path("evenodd", "M2 2H14V14H2ZM5 5H11V11H5Z"),
            ("M2 2H14V14H2ZM5 11H11V5H5Z".to_owned(), false)
        );
        // What lies in what's filled already does nothing.
        assert_eq!(
            path("nonzero", "M2 2H14V14H2ZM5 5H11V11H5Z"),
            ("M2 2H14V14H2Z".to_owned(), false)
        );
        // These cross, so that turning one can't help.
        let crossing = "M2 2H10V10H2ZM6 6H14V14H6Z";
        assert_eq!(path("evenodd", crossing), (crossing.to_owned(), true));
        let hole_where_they_cross = "M2 2H10V10H2ZM6 6V14H14V6Z";
        assert_eq!(
            path("nonzero", hole_where_they_cross),
            (hole_where_they_cross.to_owned(), false)
        );
    }

    #[test]
    fn keep_a_dot() {
        let dot = only(r#"<path d="M12 12h.01" stroke="red" stroke-linecap="round"/>"#);
        assert_eq!(dot.path, "M12 12H12.01");
    }
}

mod strokes {
    use super::*;

    #[test]
    fn stay_strokes() {
        let shape = only(
            r#"<path d="M2 2h9v9" fill="none" stroke="red" stroke-width="2" stroke-linecap="round" stroke-linejoin="bevel"/>"#,
        );
        let stroke = shape.stroke.unwrap();
        assert_eq!((shape.path.as_str(), shape.fill), ("M2 2H11V11", None));
        assert_eq!((stroke.paint, stroke.width), (RED, 2.0));
        assert_eq!((stroke.cap, stroke.join), (Cap::Round, Join::Bevel));
    }

    #[test]
    fn grow_along_with_an_even_transform() {
        let shape = only(
            r#"<path transform="rotate(90) scale(-2 2)" d="M0 0h-3" stroke="red" stroke-width="2" stroke-dasharray="1 2" stroke-dashoffset="3"/>"#,
        );
        let stroke = shape.stroke.unwrap();
        assert_eq!((shape.path.as_str(), shape.transform), ("M0 0V6", None));
        assert_eq!(
            (stroke.width, stroke.dashes, stroke.dash_offset),
            (4.0, vec![2.0, 4.0], 6.0)
        );
    }

    #[test]
    fn keep_their_own_coordinates_when_they_are_stretched() {
        let shape = only(
            r#"<path transform="translate(1 2) scale(2 1)" d="M0 0h5v5z" fill="red" stroke="red" stroke-width="2"/>"#,
        );
        assert_eq!(shape.path, "M0 0H5V5Z");
        assert_eq!(shape.transform, Some([2.0, 0.0, 0.0, 1.0, 1.0, 2.0]));
        assert_eq!((shape.stroke.unwrap().width, shape.fill), (2.0, Some(RED)));
    }

    #[test]
    fn share_a_shape_with_the_fill_when_that_draws_the_same() {
        let rect = |more: &str| {
            shapes(&format!(
                r#"<rect width="9" height="9" fill="red" stroke="black" {more}/>"#
            ))
        };
        assert_eq!(rect("").len(), 1);

        let [line, fill] = <[Shape; 2]>::try_from(rect(r#"paint-order="stroke""#)).unwrap();
        assert!(line.stroke.is_some() && fill.fill.is_some());

        let [fill, line] = <[Shape; 2]>::try_from(rect(r#"stroke-opacity=".5""#)).unwrap();
        assert_eq!((fill.opacity, line.opacity), (1.0, 0.5));
        assert!(fill.stroke.is_none() && line.fill.is_none());
    }

    #[test]
    fn leave_out_a_fill_that_shows_nothing() {
        assert_eq!(only(r#"<line x2="9" y2="9" stroke="red"/>"#).fill, None);
    }
}

mod groups {
    use super::*;

    #[test]
    fn vanish_when_they_do_nothing() {
        let both = shapes(r#"<g><g fill="red"><path d="M0 0h1v1z"/></g><path d="M0 0h2v2z"/></g>"#);
        assert_eq!(both.len(), 2);
        assert_eq!((&both[0].fill, &both[1].fill), (&Some(RED), &Some(BLACK)));
    }

    #[test]
    fn give_their_opacity_to_a_single_fill_or_stroke() {
        let shape = only(r#"<g opacity=".5"><g opacity=".5"><path d="M0 0h1v1z"/></g></g>"#);
        assert_eq!(shape.opacity, 0.25);
        let line = only(r#"<path opacity=".5" d="M0 0h9" stroke="red" stroke-opacity=".5"/>"#);
        assert_eq!(line.opacity, 0.25);
    }

    #[test]
    fn stay_for_the_opacity_of_more() {
        let two = only_group(r#"<g opacity=".5"><path d="M0 0h1v1z"/><path d="M0 0h2v2z"/></g>"#);
        assert_eq!((two.opacity, two.shapes.len()), (0.5, 2));
        let both =
            only_group(r#"<rect opacity=".5" width="9" height="9" fill="red" stroke="black"/>"#);
        assert_eq!((both.opacity, both.shapes.len()), (0.5, 1));
    }

    #[test]
    fn leave_out_what_nobody_sees() {
        let seen = shapes(
            r#"<path d="M0 0h1v1z"/><path d="M0 0h1v1z" opacity="0"/><path d="M0 0h1v1z" visibility="hidden"/>
            <path d="M0 0h1v1z" fill="none"/><g display="none"><image href="template.png"/></g>"#,
        );
        assert_eq!(seen.len(), 1);
    }

    #[test]
    fn name_their_shapes_unless_those_have_an_id() {
        let all = shapes(
            r#"<path d="M0 0h1v1z"/><g id="cat"><g><path d="M0 0h1v1z"/></g><path id="ear" d="M0 0h1v1z"/></g>"#,
        );
        let ids: Vec<Option<&str>> = all.iter().map(|shape| shape.id.as_deref()).collect();
        assert_eq!(ids, [None, Some("cat"), Some("ear")]);
    }
}

mod masks {
    use super::*;

    const CIRCLE: &str = r#"<clipPath id="c"><circle cx="12" cy="12" r="5"/></clipPath>"#;

    #[test]
    fn come_from_clips_as_white_shapes() {
        let group = only_group(&format!(
            r#"{CIRCLE}<path id="a" clip-path="url(#c)" d="M0 0h24v24z"/>"#
        ));
        let mask = group.mask.unwrap();
        let clip = shape(mask.shapes[0].clone());
        assert_eq!((mask.kind, mask.shapes.len()), (MaskType::Alpha, 1));
        assert_eq!((clip.fill, clip.opacity, clip.id), (Some(WHITE), 1.0, None));
        assert_eq!(shape(group.shapes[0].clone()).id.as_deref(), Some("a"));
    }

    #[test]
    fn leave_out_a_rectangle_that_cuts_nothing() {
        let clip = |rect: &str, clipped: &str| {
            nodes(&format!(
                r#"<clipPath id="c"><rect {rect}/></clipPath><g clip-path="url(#c)">{clipped}</g>"#
            ))
        };
        let large = r#"<path d="M-9-9h60v60z"/>"#;
        // As large as the drawing, which cuts as well.
        assert!(matches!(
            clip(r#"width="24" height="24" fill="white""#, large)[0],
            Node::Shape(_)
        ));
        assert!(matches!(
            clip(r#"width="20" height="24""#, large)[0],
            Node::Group(_)
        ));
        assert!(matches!(
            clip(r#"width="24" height="24" rx="4""#, large)[0],
            Node::Group(_)
        ));

        let small = r#"<path d="M4 4h4" stroke="red" stroke-width="4"/>"#;
        assert!(matches!(
            clip(r#"x="4" y="2" width="4" height="4""#, small)[0],
            Node::Shape(_)
        ));
        assert!(matches!(
            clip(r#"x="4" y="3" width="4" height="2""#, small)[0],
            Node::Group(_)
        ));
        assert!(matches!(
            clip(
                r#"x="4" y="2" width="4" height="4" transform="rotate(45 6 4)""#,
                small
            )[0],
            Node::Group(_)
        ));
    }

    #[test]
    fn nest_for_a_clip_in_a_clip() {
        let group = only_group(
            r#"<clipPath id="a"><circle r="9"/></clipPath><clipPath id="b" clip-path="url(#a)"><circle r="5"/></clipPath>
            <path clip-path="url(#b)" d="M0 0h24v24z"/>"#,
        );
        assert!(group.mask.is_some());
        assert!(matches!(&group.shapes[..], [Node::Group(inner)] if inner.mask.is_some()));
    }

    #[test]
    fn hide_everything_when_they_are_empty() {
        let seen = nodes(
            r#"<mask id="m"><path fill="none" d="M0 0h1v1z"/></mask><path mask="url(#m)" d="M0 0h1v1z"/><path d="M0 0h9v9z"/>"#,
        );
        assert_eq!(seen.len(), 1);
    }

    fn mask(attributes: &str, inside: &str) -> luau_svg::Mask {
        only_group(&format!(
            r#"<mask id="m" {attributes}>{inside}</mask><g mask="url(#m)"><path d="M0 0h24v24z"/></g>"#
        ))
        .mask
        .unwrap()
    }

    #[test]
    fn go_by_how_bright_they_are_unless_they_are_white_or_say_otherwise() {
        let gray = r#"<path d="M0 0h9v9z" fill="gray"/>"#;
        assert_eq!(mask("", gray).kind, MaskType::Luminance);
        assert_eq!(
            mask("", r#"<path d="M0 0h9v9z" fill="white" opacity=".5"/>"#).kind,
            MaskType::Alpha
        );
        assert_eq!(mask(r#"mask-type="alpha""#, gray).kind, MaskType::Alpha);
        // As Figma writes it.
        assert_eq!(
            mask(r#"style="mask-type:alpha""#, gray).kind,
            MaskType::Alpha
        );
    }

    #[test]
    fn go_by_how_bright_they_are_in_linear_rgb_when_they_say_so() {
        let gray = r##"<path d="M0 0h9v9z" fill="#888"/>"##;
        let linear = r#"color-interpolation="linearRGB""#;
        assert_eq!(mask(linear, gray).kind, MaskType::LinearLuminance);
        assert_eq!(
            mask(linear, r##"<path d="M0 0h9v9z" fill="#fff"/>"##).kind,
            MaskType::Alpha
        );
    }

    #[test]
    fn are_cut_by_their_own_rectangle() {
        let white = r#"<path d="M0 0h24v24z" fill="white"/>"#;
        let whole = mask(
            r#"maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24""#,
            white,
        );
        assert!(matches!(whole.shapes[..], [Node::Shape(_)]));
        let half = mask(
            r#"maskUnits="userSpaceOnUse" x="0" y="0" width="12" height="24""#,
            white,
        );
        assert!(matches!(&half.shapes[..], [Node::Group(inner)] if inner.mask.is_some()));
    }
}

mod colors {
    use super::*;

    #[test]
    fn keep_an_id_that_has_current_color_in_it() {
        let shape = only(r#"<path id="myCurrentColor" fill="CURRENTCOLOR" d="M0 0h1v1z"/>"#);
        assert_eq!(shape.id.as_deref(), Some("myCurrentColor"));
        assert_eq!(shape.fill, Some(CURRENT));
    }

    #[test]
    fn keep_current_color_apart_from_all_others() {
        let all = shapes(
            r##"<g stroke="none"><path fill="currentColor" d="M0 0h1v1z"/><path d="M0 0h1v1z"/>
            <path fill="#123456" d="M0 0h1v1z"/><path fill="#fedcba" d="M0 0h1v1z"/><path fill="CURRENTCOLOR" d="M0 0h1v1z"/></g>"##,
        );
        let fills: Vec<Paint> = all.into_iter().filter_map(|shape| shape.fill).collect();
        let others = [[0; 3], [0x12, 0x34, 0x56], [0xfe, 0xdc, 0xba]]
            .map(|rgb| Paint::Color(Color::Rgb(rgb)));
        assert_eq!(fills, [&[CURRENT], &others[..], &[CURRENT]].concat());
    }

    #[test]
    fn leave_current_color_open_whatever_the_svg_says_it_is() {
        for color in [
            r#"color="red""#,
            r#"style="color:red""#,
            r#"style="color:red !important""#,
            r#"color="red" style="fill:none;color:blue;""#,
        ] {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9" {color}><path fill="currentColor" d="M0 0h1v1z"/></svg>"#
            );
            assert_eq!(
                shape(compiled(&svg).unwrap().shapes[0].clone()).fill,
                Some(CURRENT),
                "{color}"
            );
        }
    }

    #[test]
    fn take_the_color_that_a_group_gives_to_current_color() {
        assert_eq!(
            only(r#"<g color="red"><path fill="currentColor" d="M0 0h1v1z"/></g>"#).fill,
            Some(RED)
        );
    }

    #[test]
    fn come_from_style_sheets() {
        let inside = "<style>/* ; */ .a { fill: red } .b{fill:currentColor;}</style>";
        let all = shapes(&format!(
            r#"{inside}<path class="a" d="M0 0h1v1z"/><path class="b" d="M0 0h1v1z"/>"#
        ));
        assert_eq!((&all[0].fill, &all[1].fill), (&Some(RED), &Some(CURRENT)));
    }
}

mod gradients {
    use super::*;

    const STOPS: &str = r##"<stop offset="0" stop-color="red"/><stop offset=".5" stop-color="#0000ff80"/><stop offset="100%" stop-color="currentColor"/>"##;

    fn painted(gradient: &str, shape: &str) -> Paint {
        only(&format!(r#"<defs>{gradient}</defs>{shape}"#))
            .fill
            .unwrap()
    }

    #[test]
    fn lie_where_the_shape_is() {
        let paint = painted(
            &format!(r#"<linearGradient id="g" spreadMethod="reflect">{STOPS}</linearGradient>"#),
            r#"<g transform="translate(2 0)"><rect width="10" height="5" fill="url(#g)"/></g>"#,
        );
        let Paint::Linear(line) = paint else {
            panic!("{paint:?}")
        };
        assert_eq!([line.x1, line.y1, line.x2, line.y2], [2.0, 0.0, 12.0, 0.0]);
        assert_eq!(line.spread, Spread::Reflect);
        let stops: Vec<_> = line
            .stops
            .iter()
            .map(|stop| (stop.offset, stop.color, stop.opacity))
            .collect();
        assert_eq!(
            stops,
            [
                (0.0, Color::Rgb([255, 0, 0]), 1.0),
                (0.5, Color::Rgb([0, 0, 255]), 0.502),
                (1.0, Color::Current, 1.0)
            ]
        );
    }

    #[test]
    fn keep_their_lines_when_they_are_skewed() {
        // From corner to corner in a square, stretched to twice as wide: the lines of one colour no longer stand square
        // on the diagonal.
        let paint = painted(
            &format!(r#"<linearGradient id="g" x2="1" y2="1">{STOPS}</linearGradient>"#),
            r#"<rect width="20" height="10" fill="url(#g)"/>"#,
        );
        let Paint::Linear(line) = paint else {
            panic!("{paint:?}")
        };
        assert_eq!([line.x1, line.y1, line.x2, line.y2], [0.0, 0.0, 8.0, 16.0]);
    }

    #[test]
    fn can_be_round_with_a_focus() {
        let gradient = format!(
            r#"<radialGradient id="g" gradientUnits="userSpaceOnUse" cx="5" cy="5" r="4" fx="6" fr="1">{STOPS}</radialGradient>"#
        );
        let square = |transform: &str| {
            painted(
                &gradient,
                &format!(r#"<rect transform="{transform}" width="9" height="9" fill="url(#g)"/>"#),
            )
        };
        let Paint::Radial(round) = square("scale(2)") else {
            panic!()
        };
        assert_eq!(
            [round.cx, round.cy, round.r, round.fx, round.fy, round.fr],
            [10.0, 10.0, 8.0, 12.0, 10.0, 2.0]
        );
        assert_eq!(round.transform, None);

        let Paint::Radial(oval) = square("scale(2 1)") else {
            panic!()
        };
        assert_eq!(
            (oval.cx, oval.transform),
            (5.0, Some([2.0, 0.0, 0.0, 1.0, 0.0, 0.0]))
        );
    }

    #[test]
    fn are_their_last_color_without_any_length() {
        let gradient = r#"<linearGradient id="g" x2="0"><stop stop-color="blue"/><stop offset="1" stop-color="red"/></linearGradient>"#;
        assert_eq!(
            painted(gradient, r#"<rect width="9" height="9" fill="url(#g)"/>"#),
            RED
        );
    }
}

mod text {
    use super::*;

    fn with_boxes(inside: &str) -> Result<Drawing, Error> {
        let fonts = Fonts::new([include_bytes!("fonts/boxes.ttf").to_vec()]).unwrap();
        compile(&framed(inside), &Options { fonts })
    }

    #[test]
    fn becomes_paths_in_a_font_that_is_given() {
        let drawing =
            with_boxes(r#"<text id="t" x="2" y="12" font-family="Boxes" font-size="10">AA</text>"#)
                .unwrap();
        let letters = shape(drawing.shapes[0].clone());
        assert_eq!(letters.path, "M2 12V2H7V12ZM12 12V2H17V12Z");
        assert_eq!(letters.id.as_deref(), Some("t"));
    }

    #[test]
    fn is_an_error_in_any_other() {
        for (attributes, letter, expected) in [
            (
                r#"font-family="Arial, sans-serif""#,
                "A",
                "text in Arial, sans-serif",
            ),
            ("", "A", "without a font-family"),
            (r#"font-family="Boxes""#, "B", "B"),
            (
                r#"font-family="Boxes" font-weight="bold""#,
                "A",
                "no bold font",
            ),
        ] {
            let said = with_boxes(&format!(r#"<text y="9" {attributes}>{letter}</text>"#))
                .unwrap_err()
                .to_string();
            assert!(said.contains(expected), "{said:?} doesn't say {expected:?}");
        }
    }

    #[test]
    fn needs_a_font_that_is_one() {
        assert_eq!(Fonts::new([b"not a font".to_vec()]).unwrap_err(), 0);
    }
}

mod filters {
    use super::*;

    const SRGB: &str = r#"color-interpolation-filters="sRGB" x="-9" y="-9" width="40" height="40" filterUnits="userSpaceOnUse""#;
    const HARD: &str = r#"<feColorMatrix in="SourceAlpha" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 127 0" result="hard"/>"#;
    const SQUARE: &str = r#"<path d="M2 2h4v4h-4z"/>"#;

    const CHANGED: &[(&str, [u8; 3])] = &[
        ("brightness(.5)", [7, 82, 117]),
        ("brightness(150%)", [21, 248, 255]),
        ("contrast(2)", [0, 203, 255]),
        ("contrast(.25)", [99, 137, 154]),
        ("grayscale(1)", [138, 138, 138]),
        ("grayscale(.4)", [64, 154, 195]),
        ("hue-rotate(90deg)", [233, 97, 255]),
        ("hue-rotate(-1rad)", [0, 187, 85]),
        ("invert(1)", [241, 90, 22]),
        ("invert(.3)", [82, 142, 170]),
        ("saturate(0)", [138, 138, 138]),
        ("saturate(2.5)", [0, 206, 255]),
        ("sepia(1)", [176, 157, 122]),
        ("sepia(50%)", [95, 161, 178]),
        (
            "invert(.2) sepia(1) saturate(4) hue-rotate(80deg)",
            [28, 205, 63],
        ),
    ];

    fn with(steps: &str, inside: &str) -> String {
        format!(r#"<filter id="f" {SRGB}>{steps}</filter><g filter="url(#f)">{inside}</g>"#)
    }

    fn shadow(color: [u8; 3]) -> Shadow {
        Shadow {
            color: Color::Rgb(color),
            opacity: 1.0,
            x: 0.0,
            y: 0.0,
            spread: [0.0; 2],
            blur: [0.0; 2],
            inner: false,
            solid: false,
            knockout: false,
        }
    }

    #[test]
    fn blur_as_far_as_the_drawing_is_stretched() {
        let blur = with(r#"<feGaussianBlur stdDeviation=".5"/>"#, SQUARE);
        let group = only_group(&format!(r#"<g transform="scale(2)">{blur}</g>"#));
        assert_eq!((group.blur, group.shapes.len()), ([1.0; 2], 1));
        let twice = r#"<feGaussianBlur stdDeviation=".3"/><feGaussianBlur stdDeviation=".4"/>"#;
        assert_eq!(only_group(&with(twice, SQUARE)).blur, [0.5; 2]);
        let none = r#"<feGaussianBlur stdDeviation="0"/>"#;
        assert_eq!(shapes(&with(none, SQUARE)).len(), 1);
    }

    #[test]
    fn cast_the_same_shadow_however_they_say_it() {
        let expected = Shadow {
            opacity: 0.5,
            x: 1.0,
            y: 2.0,
            blur: [0.5; 2],
            ..shadow([255, 0, 0])
        };
        let red =
            r#"<feColorMatrix values="0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 0 0 .5 0" result="s"/>"#;
        for steps in [
            r#"<feDropShadow dx="1" dy="2" stdDeviation=".5" flood-color="red" flood-opacity=".5"/>"#.to_owned(),
            // Figma
            format!(
                r#"<feFlood flood-opacity="0" result="back"/>{HARD}<feOffset dx="1" dy="2"/><feGaussianBlur stdDeviation=".5"/>
                <feComposite in2="hard" operator="out"/>{red}<feBlend in2="back" result="s"/><feBlend in="SourceGraphic" in2="s"/>"#
            ),
            // Sketch
            format!(
                r#"<feOffset dx="1" dy="2" in="SourceAlpha"/><feGaussianBlur stdDeviation=".5"/>{red}
                <feMerge><feMergeNode in="s"/><feMergeNode in="SourceGraphic"/></feMerge>"#
            ),
            // Inkscape
            r#"<feFlood flood-color="red" flood-opacity=".5" result="flood"/><feComposite in="flood" in2="SourceGraphic" operator="in"/>
            <feGaussianBlur stdDeviation=".5"/><feOffset dx="1" dy="2" result="s"/><feComposite in="SourceGraphic" in2="s" operator="over"/>"#.to_owned(),
        ] {
            let group = only_group(&with(&steps, SQUARE));
            assert_eq!(group.shadows, std::slice::from_ref(&expected), "{steps}");
            assert!(!group.shadow_only && group.blur == [0.0; 2]);
        }
    }

    #[test]
    fn cast_a_solid_shadow_of_what_is_see_through() {
        let steps = format!(
            r#"{HARD}<feOffset dx="1"/><feComposite in2="hard" operator="out" result="s"/><feBlend in="SourceGraphic" in2="s"/>"#
        );
        let pale = r#"<path d="M2 2h4v4h-4z" opacity=".5"/>"#;
        let group = only_group(&with(&steps, pale));
        let expected = Shadow {
            x: 1.0,
            solid: true,
            knockout: true,
            ..shadow([0, 0, 0])
        };
        assert_eq!(group.shadows, [expected]);
        let covered = format!("{SQUARE}{pale}");
        assert!(!only_group(&with(&steps, &covered)).shadows[0].solid);
    }

    #[test]
    fn cast_shadows_inside_over_one_another() {
        let inner = |x: u8, color: &str, under: &str| {
            format!(
                r#"{HARD}<feOffset dx="{x}"/><feComposite in2="hard" operator="arithmetic" k2="-1" k3="1"/>
                <feColorMatrix values="{color} 0 0 0 1 0"/><feBlend in2="{under}" result="r{x}"/>"#
            )
        };
        let red = inner(1, "0 0 0 0 1 0 0 0 0 0 0 0 0 0 0", "SourceGraphic");
        let blue = inner(2, "0 0 0 0 0 0 0 0 0 0 0 0 0 0 1", "r1");
        let inside = |x: f64, color: [u8; 3]| Shadow {
            x,
            inner: true,
            ..shadow(color)
        };
        let group = only_group(&with(&format!("{red}{blue}"), SQUARE));
        assert_eq!(
            group.shadows,
            [inside(1.0, [255, 0, 0]), inside(2.0, [0, 0, 255])]
        );
        let blurred = format!(r#"{red}<feGaussianBlur stdDeviation="1"/>"#);
        let group = only_group(&with(&blurred, SQUARE));
        assert_eq!((group.blur, group.shadows.len()), ([1.0; 2], 0));
        assert!(matches!(&group.shapes[..], [Node::Group(inner)] if inner.shadows.len() == 1));
    }

    #[test]
    fn can_leave_only_the_shadow() {
        let steps = r#"<feOffset dx="1" in="SourceAlpha"/>"#;
        let group = only_group(&with(steps, r#"<path id="a" d="M2 2h4v4h-4z"/>"#));
        assert!(group.shadow_only);
        let drawing = compiled(&framed(&with(steps, r#"<path id="a" d="M2 2h4v4h-4z"/>"#)));
        assert!(drawing.unwrap().ids().is_empty());
    }

    #[test]
    fn can_cast_a_shadow_of_a_shadow() {
        let twice = r#"<feDropShadow dx="1" dy="0" stdDeviation="0"/><feDropShadow dx="2" dy="0" stdDeviation="0"/>"#;
        let group = only_group(&with(twice, SQUARE));
        assert_eq!(group.shadows[0].x, 2.0);
        assert!(matches!(&group.shapes[..], [Node::Group(inner)] if inner.shadows[0].x == 1.0));
    }

    #[test]
    fn can_glow() {
        let glow = r#"<feGaussianBlur stdDeviation="1" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge>"#;
        let all = nodes(&with(glow, SQUARE));
        assert!(matches!(&all[..], [Node::Group(under), Node::Shape(_)] if under.blur == [1.0; 2]));
    }

    #[test]
    fn take_the_colour_that_the_game_gives() {
        let steps = r#"<feDropShadow dx="1" dy="0" stdDeviation="0" flood-color="currentColor"/>"#;
        let group = only_group(&with(
            steps,
            r#"<path d="M2 2h4v4h-4z" fill="currentColor"/>"#,
        ));
        assert_eq!(group.shadows[0].color, Color::Current);
        let Node::Shape(shape) = &group.shapes[0] else {
            panic!("no shape");
        };
        assert_eq!(shape.fill, Some(Paint::Color(Color::Current)));
    }

    #[test]
    fn read_colours_in_linear_rgb_unless_they_say_otherwise() {
        let steps = r#"<feColorMatrix values="0 0 0 0 .5 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0"/>"#;
        let linear = with(steps, SQUARE).replace("sRGB", "linearRGB");
        assert_eq!(
            only_group(&linear).shadows[0].color,
            Color::Rgb([188, 0, 0])
        );
    }

    #[test]
    fn are_cut_by_their_region_where_that_shows() {
        let blur = |x: &str| {
            let region = format!(r#"<filter id="f" x="{x}" y="-1" width="3" height="3">"#);
            format!(
                r#"{region}<feGaussianBlur stdDeviation="1"/></filter><path d="M2 2h4v4h-4z" filter="url(#f)"/>"#
            )
        };
        assert!(only_group(&blur("-1")).mask.is_none());
        let mask = only_group(&blur("0")).mask.unwrap();
        assert_eq!(shape(mask.shapes[0].clone()).path, "M2-2H14V10H2Z");
    }

    #[test]
    fn are_cut_by_a_clip_that_fits_the_shape() {
        let steps = r#"<feDropShadow dx="2" dy="0" stdDeviation="0"/>"#;
        let clip = r#"<clipPath id="c"><path d="M2 2h4v4h-4z"/></clipPath>"#;
        let filtered = with(steps, SQUARE);
        let inside = format!(r#"{clip}<g clip-path="url(#c)">{filtered}</g>"#);
        assert!(only_group(&inside).mask.is_some());
        let plain = format!(r#"{clip}<g clip-path="url(#c)">{SQUARE}</g>"#);
        assert_eq!(shapes(&plain).len(), 1);
    }

    fn linear(steps: &str, inside: &str) -> String {
        with(steps, inside).replace("sRGB", "linearRGB")
    }

    const GLASS: &str = r#"<path d="M2 2h4v4h-4z" fill="white" opacity=".5"/>"#;
    const TWO: &str = r#"<path d="M2 2h4v4h-4z" fill="red"/><path d="M6 2h4v4h-4z" fill="blue"/>"#;

    #[test]
    fn mix_in_linear_rgb_where_that_shows() {
        let drop = r#"<feDropShadow dx="1" dy="0" stdDeviation="1"/>"#;
        let blur = r#"<feGaussianBlur stdDeviation="1"/>"#;
        for (steps, inside, expected) in [
            (drop, SQUARE, false),
            (drop, GLASS, true),
            (blur, SQUARE, false),
            (blur, TWO, true),
        ] {
            let group = only_group(&linear(steps, inside));
            assert_eq!(group.linear, expected, "{steps} {inside}");
            assert!(!only_group(&with(steps, inside)).linear);
        }
    }

    #[test]
    fn leave_what_was_mixed_before_them_as_it_was() {
        let faded = format!(r#"{SQUARE}<g opacity=".5">{TWO}</g>"#);
        let blurred = only_group(&linear(r#"<feGaussianBlur stdDeviation="1"/>"#, &faded));
        assert!(blurred.linear);
        assert!(
            matches!(&blurred.shapes[..], [Node::Group(all)] if !all.linear && all.shapes.len() == 2)
        );
        let glow = r#"<feGaussianBlur stdDeviation="1" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge>"#;
        let glowing = only_group(&linear(
            glow,
            &format!("{TWO}{}", GLASS.replace("M2 2", "M2 9")),
        ));
        assert!(glowing.linear);
        assert!(
            matches!(&glowing.shapes[..], [Node::Group(under), Node::Group(over)] if under.linear && !over.linear)
        );
    }

    #[test]
    fn can_mix_in_both_ways() {
        let steps = r#"<feGaussianBlur stdDeviation="1"/><feDropShadow dx="1" dy="0" stdDeviation="0" color-interpolation-filters="linearRGB"/>"#;
        let outer = only_group(&with(steps, TWO));
        assert!(outer.linear && outer.shadows.len() == 1);
        assert!(
            matches!(&outer.shapes[..], [Node::Group(inner)] if !inner.linear && inner.blur == [1.0; 2])
        );
        let twice = r#"<feGaussianBlur stdDeviation="1"/><feGaussianBlur stdDeviation="1" color-interpolation-filters="linearRGB"/>"#;
        let outer = only_group(&with(twice, TWO));
        assert!(outer.linear && matches!(&outer.shapes[..], [Node::Group(inner)] if !inner.linear));
    }

    #[test]
    fn can_spread() {
        let spread = |steps: &str| only_group(&with(steps, SQUARE)).spread;
        let wide = r#"<feMorphology operator="dilate" radius="1 .5"/>"#;
        assert_eq!(spread(wide), [1.0, 0.5]);
        assert_eq!(spread(&wide.repeat(2)), [2.0, 1.0]);
        assert_eq!(spread(r#"<feMorphology radius="1"/>"#), [-1.0; 2]);
        assert_eq!(
            spread(r#"<feMorphology operator="dilate" radius="-1 2"/>"#),
            [0.0, 2.0]
        );
        assert_eq!(nodes(&with("<feMorphology/>", SQUARE)).len(), 1);

        let back = only_group(&with(
            &format!(r#"{wide}<feMorphology radius="1"/>"#),
            SQUARE,
        ));
        assert_eq!(back.spread, [-1.0; 2]);
        assert!(matches!(&back.shapes[..], [Node::Group(inner)] if inner.spread == [1.0, 0.5]));
        let blurred = format!(r#"<feGaussianBlur stdDeviation="1"/>{wide}"#);
        let after = only_group(&with(&blurred, SQUARE));
        assert!(after.blur == [0.0; 2] && after.spread == [1.0, 0.5]);
    }

    #[test]
    fn keep_a_spread_that_goes_on_the_other_way_apart() {
        let across =
            r#"<feMorphology radius="0 2"/><feMorphology operator="dilate" radius="2 0"/>"#;
        let group = only_group(&with(across, SQUARE));
        assert_eq!(group.spread, [2.0, 0.0]);
        assert!(matches!(&group.shapes[..], [Node::Group(inner)] if inner.spread == [0.0, -2.0]));
    }

    #[test]
    fn end_at_their_region_after_each_step() {
        let steps = |first: &str| {
            format!(
                r#"<filter id="f" filterUnits="userSpaceOnUse" x="1" y="1" width="6" height="6" color-interpolation-filters="sRGB">{first}<feGaussianBlur stdDeviation="1"/></filter><g filter="url(#f)">{SQUARE}</g>"#
            )
        };
        let within = only_group(&steps(r#"<feMorphology operator="dilate" radius="1"/>"#));
        assert_eq!((within.spread, within.blur), ([1.0; 2], [1.0; 2]));
        let past = only_group(&steps(r#"<feMorphology operator="dilate" radius="3"/>"#));
        assert!(past.spread == [0.0; 2] && past.blur == [1.0; 2] && past.mask.is_some());
        assert!(
            matches!(&past.shapes[..], [Node::Group(inner)] if inner.spread == [3.0; 2] && inner.mask.is_some())
        );
    }

    #[test]
    fn can_cast_a_shadow_that_is_spread() {
        // Figma
        let drop = format!(
            r#"{HARD}<feMorphology radius="2" operator="dilate" in="SourceAlpha"/><feOffset dx="1"/><feGaussianBlur stdDeviation=".5"/>
            <feComposite in2="hard" operator="out" result="s"/><feBlend in="SourceGraphic" in2="s"/>"#
        );
        let expected = Shadow {
            x: 1.0,
            spread: [2.0; 2],
            blur: [0.5; 2],
            ..shadow([0, 0, 0])
        };
        let group = only_group(&with(&drop, SQUARE));
        assert_eq!(group.shadows, [expected]);
        let inner = format!(
            r#"{HARD}<feMorphology radius="1" in="SourceAlpha"/><feComposite in2="hard" operator="arithmetic" k2="-1" k3="1"/>
            <feBlend in2="SourceGraphic"/>"#
        );
        let group = only_group(&with(&inner, SQUARE));
        assert!(group.shadows[0].inner && group.shadows[0].spread == [-1.0; 2]);
        refuses(&with(&drop, GLASS), "cuts something else than a shadow");
    }

    #[test]
    fn can_go_further_one_way_than_the_other() {
        let blur = with(r#"<feGaussianBlur stdDeviation="1 2"/>"#, SQUARE);
        let even = with(r#"<feGaussianBlur stdDeviation="1"/>"#, SQUARE);
        let within = |transform: &str, inside: &str| {
            only_group(&format!(r#"<g transform="{transform}">{inside}</g>"#))
        };
        assert_eq!(only_group(&blur).blur, [1.0, 2.0]);
        assert_eq!(within("scale(1 2)", &even).blur, [1.0, 2.0]);
        assert_eq!(within("rotate(90 4 4)", &blur).blur, [2.0, 1.0]);
        assert_eq!(within("rotate(30 4 4)", &even).transform, None);
        for (transform, inside) in [("rotate(30)", &blur), ("skewX(30) scale(2)", &even)] {
            let turned = within(transform, inside);
            assert!(turned.transform.is_some(), "{transform}");
            assert!(
                matches!(&turned.shapes[..], [Node::Group(inner)] if inner.blur[0] > 0.0 && inner.transform.is_none())
            );
        }
    }

    #[test]
    fn can_move_a_copy_in_its_own_colours() {
        let copy = r#"<feOffset dx="1" result="o"/><feMerge><feMergeNode in="o"/><feMergeNode in="SourceGraphic"/></feMerge>"#;
        let all = nodes(&with(copy, SQUARE));
        assert!(
            matches!(&all[..], [Node::Group(moved), Node::Shape(_)] if moved.transform == Some([1.0, 0.0, 0.0, 1.0, 1.0, 0.0]))
        );
    }

    #[test]
    fn are_refused_when_they_grow_without_end() {
        let glow = r#"<feGaussianBlur stdDeviation="1" result="b"/><feMerge result="r"><feMergeNode in="r"/><feMergeNode in="b"/></feMerge>"#;
        let first = r#"<feMerge result="r"><feMergeNode in="SourceGraphic"/></feMerge>"#;
        refuses(
            &with(&format!("{first}{}", glow.repeat(20)), SQUARE),
            "so many steps",
        );
    }

    #[test]
    fn are_refused_when_they_grow_in_one_another() {
        let copy = r#"<feOffset dx="1" result="o"/><feMerge><feMergeNode in="o"/><feMergeNode in="SourceGraphic"/></feMerge>"#;
        let nested = (0..12).fold(SQUARE.to_owned(), |inside, index| {
            with(copy, &inside)
                .replace("\"f\"", &format!("\"f{index}\""))
                .replace("#f)", &format!("#f{index})"))
        });
        refuses(&nested, "so many steps");
    }

    fn fill(inside: &str) -> Color {
        match only(inside).fill {
            Some(Paint::Color(color)) => color,
            other => panic!("not one colour: {other:?}"),
        }
    }

    #[test]
    fn can_be_functions_of_css() {
        let shape = |filter: &str| {
            format!(r#"<path d="M2 2h4v4h-4z" fill="red" stroke="red" style="filter:{filter}"/>"#)
        };
        // None of it is cut off, however far it goes.
        let cast = only_group(&shape("drop-shadow(9px 2px 3px blue)"));
        let expected = Shadow {
            x: 9.0,
            y: 2.0,
            blur: [3.0; 2],
            ..shadow([0, 0, 255])
        };
        assert_eq!((cast.shadows, cast.mask), (vec![expected], None));
        for color in [
            "rgba(0, 0, 255, .5)",
            "hsl(240 100% 50% / 50%)",
            "rgb(0 0 255 / .5)",
        ] {
            let cast = only_group(&shape(&format!("drop-shadow({color} 1px 0) opacity(1)")));
            assert_eq!(cast.shadows[0].color, Color::Rgb([0, 0, 255]), "{color}");
            assert!((cast.shadows[0].opacity - 0.5).abs() < 0.01);
        }
        let blurred = only_group(&shape("blur(4px)"));
        assert_eq!((blurred.blur, blurred.mask), ([4.0; 2], None));
        assert_eq!(only_group(&shape("opacity(50%)")).opacity, 0.5);
        assert!(nodes(&shape("blur(0)")).len() == 1 && nodes(&shape("none")).len() == 1);
    }

    #[test]
    fn can_follow_one_another() {
        let steps = "grayscale(1) drop-shadow(1px 0 0 red) blur(1px) drop-shadow(2px 0 0 blue)";
        let outer = only_group(&format!(
            r#"<path d="M2 2h4v4h-4z" fill="red" filter="{steps}"/>"#
        ));
        assert_eq!(outer.shadows[0].x, 2.0);
        let [Node::Group(blurred)] = &outer.shapes[..] else {
            panic!("not blurred: {outer:?}");
        };
        let [Node::Group(inner)] = &blurred.shapes[..] else {
            panic!("no shadow in it: {blurred:?}");
        };
        assert!(blurred.blur == [1.0; 2] && inner.shadows[0].color == Color::Rgb([255, 0, 0]));
        assert_eq!(
            shape(inner.shapes[0].clone()).fill,
            Some(Paint::Color(Color::Rgb([54; 3])))
        );

        let two = format!(
            r#"<filter id="a" {SRGB}><feOffset dx="1"/></filter><filter id="b" {SRGB}><feGaussianBlur stdDeviation="1"/></filter>
            <path d="M2 2h4v4h-4z" filter="url(&quot;#a&quot;) url('#b')"/>"#
        );
        assert_eq!(only_group(&two).blur, [1.0; 2]);
    }

    #[test]
    fn keep_the_region_of_a_filter_beside_a_function() {
        let region = r#"x="-.5" y="-.5" width="2" height="2" color-interpolation-filters="sRGB""#;
        let all = nodes(&format!(
            r#"<filter id="f" {region}><feGaussianBlur stdDeviation="2"/></filter>
            <path d="M8 8h2v2h-2z" filter="url(#f)"/><path d="M14 8h2v2h-2z" filter="blur(2px)"/>"#
        ));
        assert!(
            matches!(&all[..], [Node::Group(cut), Node::Group(whole)] if cut.mask.is_some() && whole.mask.is_none())
        );
    }

    #[test]
    fn are_cut_by_a_clip_as_far_as_a_function_goes() {
        let clip = r#"<clipPath id="c"><path d="M1 1h6v6h-6z"/></clipPath>"#;
        for (filter, is_cut) in [("drop-shadow(9px 0 0)", true), ("invert(1)", false)] {
            let inside = format!(
                r#"{clip}<g clip-path="url(#c)"><g><path d="M2 2h4v4h-4z" filter="{filter}"/></g></g>"#
            );
            let is_masked =
                matches!(&nodes(&inside)[..], [Node::Group(group)] if group.mask.is_some());
            assert_eq!(is_masked, is_cut, "{filter}");
        }
    }

    #[test]
    fn change_colours_as_a_browser_does() {
        // What Chrome shows for each.
        for (filter, expected) in CHANGED {
            let color = fill(&format!(
                r##"<path d="M2 2h4v4h-4z" fill="#0ea5e9" filter="{filter}"/>"##
            ));
            let Color::Rgb(color) = color else {
                panic!("not a colour: {filter}");
            };
            // It rounds after each step, and down.
            let is_near = (0..3).all(|part| color[part].abs_diff(expected[part]) <= 3);
            assert!(is_near, "{filter}: {color:?}, and not {expected:?}");
        }
    }

    #[test]
    fn give_a_gradient_the_stops_that_a_change_needs() {
        let stops = |filter: &str| {
            let shape = only(&format!(
                r#"<linearGradient id="g"><stop/><stop offset="1" stop-color="white"/></linearGradient><path d="M2 2h4v4h-4z" fill="url(#g)" filter="{filter}"/>"#
            ));
            shape.fill.unwrap().stops().to_vec()
        };
        assert_eq!(stops("invert(1)").len(), 2);
        let steep = stops("contrast(2)");
        assert!(steep.len() > 4, "{steep:?}");
        let quarter = steep.iter().find(|stop| stop.offset == 0.25).unwrap();
        assert_eq!(quarter.color, Color::Rgb([0; 3]));
        let jump = r#"<linearGradient id="g"><stop/><stop offset="1" stop-color="white"/></linearGradient><filter id="f" color-interpolation-filters="sRGB"><feComponentTransfer><feFuncR type="discrete" tableValues="0 1"/></feComponentTransfer></filter><path d="M2 2h4v4h-4z" fill="url(#g)" filter="url(#f)"/>"#;
        let jump = only(jump).fill.unwrap().stops().to_vec();
        assert!(
            jump.iter()
                .zip(&jump[1..])
                .any(|(one, other)| { one.offset == other.offset && one.color != other.color })
        );
        assert!(steep.is_sorted_by(|one, other| one.offset <= other.offset));
    }

    #[test]
    fn leave_a_mask_and_a_hidden_shape_when_they_change_colours() {
        let inside = r#"<mask id="m"><path d="M2 2h9v9h-9z" fill="white"/></mask><g filter="invert(1)"><path d="M2 2h4v4h-4z" fill="red" mask="url(#m)" id="a"/></g>"#;
        let group = only_group(inside);
        let mask = group.mask.unwrap();
        assert_eq!(shape(mask.shapes[0].clone()).fill, Some(WHITE));
        assert_eq!(
            shape(group.shapes[0].clone()).fill,
            Some(Paint::Color(Color::Rgb([0, 255, 255])))
        );
    }

    #[test]
    fn do_not_change_what_they_cannot_know() {
        let current = r#"<path d="M2 2h4v4h-4z" fill="currentColor" filter="FILTER"/>"#;
        refuses(
            &current.replace("FILTER", "invert(1)"),
            "to change currentColor, which only the game knows",
        );
        assert_eq!(
            only(&current.replace("FILTER", "invert(0)")).fill,
            Some(CURRENT)
        );
        let black = current.replace("FILTER", "brightness(0)");
        assert_eq!(only_group(&black).shadows[0].color, Color::Rgb([0; 3]));

        let over = |filter: &str| {
            format!(
                r#"<g filter="{filter}"><path d="M2 2h4v4h-4z" fill="red"/><path d="M2 2h4v4h-4z" fill="blue" opacity=".5"/></g>"#
            )
        };
        refuses(
            &over("contrast(3)"),
            "colours that show through one another",
        );
        assert_eq!(nodes(&over("grayscale(1)")).len(), 2);
        let sheer = r#"<linearGradient id="g"><stop/><stop offset="1" stop-color="red" stop-opacity=".2"/></linearGradient><path d="M2 2h4v4h-4z" fill="url(#g)" filter="contrast(3)"/>"#;
        assert_eq!(nodes(sheer).len(), 1);
    }

    #[test]
    fn are_refused_when_they_do_anything_else() {
        refuses(
            &format!("{}{SQUARE}", with(r#"<feFlood flood-color="red"/>"#, "")),
            "a <feFlood>",
        );
        for (steps, expected) in [
            (r#"<feTurbulence baseFrequency="1"/>"#, "a <feTurbulence>"),
            (r#"<feFlood/>"#, "a <feFlood> that isn't cut"),
            (
                r#"<feColorMatrix type="luminanceToAlpha"/>"#,
                "makes its opacity from the colours",
            ),
            (
                r#"<feColorMatrix values="1 0 0 0 0 0 1 0 0 0 0 0 1 0 0 0 0 0 2 0"/>"#,
                "makes it more opaque",
            ),
            (
                r#"<feComponentTransfer><feFuncA type="table" tableValues="0 1 0"/></feComponentTransfer>"#,
                "a <feFuncA>",
            ),
            (
                r#"<feGaussianBlur width="2" stdDeviation="1"/>"#,
                "of its own",
            ),
            (
                r#"<feOffset dx="1"/><feComposite in2="SourceGraphic" operator="out"/>"#,
                "that's cut or made opaque",
            ),
            (
                r#"<feGaussianBlur stdDeviation="1"/><feBlend in2="SourceGraphic" mode="screen"/>"#,
                r#"blending with "screen""#,
            ),
        ] {
            refuses(&with(steps, SQUARE), expected);
        }
    }
}

#[test]
fn a_gradient_can_be_mixed_in_linear_rgb() {
    let is_linear = |end: &str| {
        let shape = only(&format!(
            r#"<linearGradient id="g" color-interpolation="linearRGB"><stop stop-color="red"/><stop offset="1" stop-color="{end}"/></linearGradient><path d="M0 0h1v1z" fill="url(#g)"/>"#
        ));
        matches!(shape.fill, Some(Paint::Linear(gradient)) if gradient.linear)
    };
    assert!(is_linear("blue") && !is_linear("red"));
}

#[test]
fn a_shape_has_hard_edges_when_it_says_so() {
    let path = r#"<path d="M0 0h4v4z" stroke="red" stroke-opacity=".5""#;
    for (kind, expected) in [
        ("crispEdges", true),
        ("optimizeSpeed", true),
        ("geometricPrecision", false),
        ("auto", false),
    ] {
        let all = shapes(&format!(r#"<g shape-rendering="{kind}">{path}/></g>"#));
        assert!(all.len() == 2 && all.iter().all(|shape| shape.crisp == expected));
    }
    assert!(only(r#"<path d="M0 0h4v4z" style="shape-rendering:crispEdges"/>"#).crisp);
    let clip = r#"<clipPath id="c"><circle r="4" shape-rendering="crispEdges"/></clipPath><path d="M0 0h9v9z" clip-path="url(#c)"/>"#;
    assert!(!shape(only_group(clip).mask.unwrap().shapes[0].clone()).crisp);
}

mod mistakes {
    use super::*;

    #[test]
    fn are_told_for_what_cannot_be_drawn() {
        let shape = r#"d="M0 0h1v1z""#;
        for (inside, expected) in [
            (
                format!(r#"<path {shape} filter="blur(2%)"/>"#),
                "filter: blur(2%) can't be read: a percentage",
            ),
            (
                format!(r#"<path {shape} filter="blur(2)"/>"#),
                "needs a unit, as in 2px",
            ),
            (
                r#"<path d="M0 2h9" stroke="red" filter="blur(2px)"/>"#.to_owned(),
                "a line that's straight across or down",
            ),
            (
                format!(r#"<path {shape} filter="blur(2px) url(#f)"/>"#),
                r#"nothing called "f""#,
            ),
            (
                format!(r#"<path {shape} filter="url(other.svg#f)"/>"#),
                "leads out of the file",
            ),
            (
                format!(r#"<path {shape} style="filter:url(#f)"/>"#),
                r#"nothing called "f""#,
            ),
            (
                format!(
                    r#"<filter><feFlood style="color-interpolation-filters:srgb"/></filter><path {shape}/>"#
                ),
                "write it as sRGB",
            ),
            (
                format!(r#"<path {shape} style="shape-rendering:crispedges"/>"#),
                "write it as crispEdges",
            ),
            (
                format!(r#"<filter color-interpolation-filters="auto"/><path {shape}/>"#),
                "write sRGB or linearRGB",
            ),
            (
                format!(r#"<path {shape} style="mix-blend-mode:multiply"/>"#),
                "blending",
            ),
            (
                format!(r#"<style>.a{{mix-blend-mode:multiply}}</style><path {shape} class="a"/>"#),
                "blending",
            ),
            (
                r#"<image href="a.png" width="9" height="9"/>"#.to_owned(),
                "an image",
            ),
            (
                format!(
                    r#"<pattern id="p" width="1" height="1"><path {shape}/></pattern><path {shape} fill="url(#p)"/>"#
                ),
                "a pattern",
            ),
            (
                format!(r#"<path {shape}><animate attributeName="d"/></path>"#),
                "can't move",
            ),
            (
                format!("<style>@keyframes a{{}} path{{animation:a 1s}}</style><path {shape}/>"),
                "@keyframes",
            ),
            (
                r#"<foreignObject><p/></foreignObject>"#.to_owned(),
                "a <foreignObject>",
            ),
            ("<script>go()</script>".to_owned(), "a script"),
            (
                format!(r#"<path {shape} fill="url(#gone)"/>"#),
                r#"nothing called "gone""#,
            ),
            (
                r##"<use href="#gone"/>"##.to_owned(),
                r#"nothing called "gone""#,
            ),
            (
                r#"<use href="other.svg#a"/>"#.to_owned(),
                "outside the file",
            ),
            (
                format!(r#"<path {shape} clip-path="url(other.svg#a)"/>"#),
                "leads out of the file",
            ),
            (
                format!(r#"<path {shape} clip-path="circle(4px)"/>"#),
                "clip-path: circle(4px) can't be drawn",
            ),
            (
                format!(r#"<g id="g"/><path {shape} mask="url(#g)"/>"#),
                "can't be a mask",
            ),
            (
                format!(r#"<path {shape} vector-effect="non-scaling-stroke"/>"#),
                "vector-effect",
            ),
            (
                format!(r#"<path {shape} style="rotate:45deg"/>"#),
                "rotate: 45deg in CSS",
            ),
            (format!(r#"<path {shape} fill="var(--a)"/>"#), "var(--a)"),
            (
                format!(r#"<style>@media print{{path{{fill:red}}}}</style><path {shape}/>"#),
                "@media",
            ),
            (
                format!(r#"<path {shape} style="--a:1;fill:red"/>"#),
                "its CSS can't be read",
            ),
            (
                r#"<path d="M0 0h5 nonsense 3"/>"#.to_owned(),
                "its path can't be read",
            ),
            (
                r#"<polygon points="0 0 1 1 2"/>"#.to_owned(),
                "has an x and no y",
            ),
            (
                format!(r#"<path {shape} stroke="red" stroke-dasharray="1 x"/>"#),
                "stroke-dasharray",
            ),
            (
                format!(
                    r#"<clipPath id="c"><g><path {shape}/></g></clipPath><path {shape} clip-path="url(#c)"/>"#
                ),
                "a <g> in a <clipPath>",
            ),
            (String::new(), "nothing in it to see"),
        ] {
            refuses(&inside, expected);
        }
    }

    #[test]
    fn come_all_at_once_with_their_lines() {
        let said = mistakes(&framed(
            "\n<image href='a.png'/>\n<path d='M0 0h1v1z' filter='url(#a)'/>\n<blink/>",
        ));
        let lines: Vec<&str> = said
            .lines()
            .map(|line| line.split(':').next().unwrap())
            .collect();
        assert_eq!(lines, ["line 2", "line 3", "line 4"]);
    }

    #[test]
    fn are_told_for_what_is_no_svg() {
        assert!(mistakes("<svg").starts_with("line 1: it can't be read"));
        assert!(mistakes("<html/>").contains("no <svg>"));
        assert!(mistakes("").contains("can't be read"));
    }

    #[test]
    fn are_not_what_an_editor_keeps_for_itself() {
        let svg = r#"<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
            <svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
                xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.dtd" viewBox="0 0 9 9">
            <title>A</title><desc>B</desc><metadata><a/></metadata><sodipodi:namedview inkscape:zoom="2"/>
            <filter id="unused"><feFlood/></filter>
            <g inkscape:label="Layer" style="-inkscape-font-specification:'Sans, Bold';font-variant:normal"><path d="M0 0h1v1z"/></g></svg>"#;
        assert_eq!(compiled(svg).unwrap().shapes.len(), 1);
    }

    #[test]
    fn are_not_what_no_browser_would_draw_either() {
        let seen = nodes(
            r#"<rect height="3"/><circle r="0"/><path d=""/><text letter-spacing="normal"/><path d="M0 0h1v1z"/>"#,
        );
        assert_eq!(seen.len(), 1);
    }
}
