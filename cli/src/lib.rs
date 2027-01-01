//! Compiles .svg files into data that the Luau half of luau-svg draws.
//!
//! [`compile`] turns the text of one file into a [`Drawing`], and [`luau::module`] turns drawings into a module.
//! [`project`] does both for all that a `luau-svg.toml` lists, and [`icons`] fetches more files for it.

#![forbid(unsafe_code)]

mod change;
mod colors;
mod compile;
mod convert;
mod drawing;
mod effects;
mod files;
mod fonts;
mod geometry;
mod heard;
mod names;
mod source;
mod turning;

pub mod icons;
pub mod luau;
pub mod project;
pub mod roblox_ts;
pub mod start;
pub mod watch;

pub use compile::{Error, Options, Problem, compile};
pub use drawing::{
    Cap, Color, Drawing, Group, Join, LinearGradient, Mask, MaskType, Node, Paint, RadialGradient,
    Shadow, Shape, Spread, Stop, Stroke,
};
pub use fonts::Fonts;
pub use names::Names;
