use std::fmt::Write as _;

use crate::{InlineModule, ModuleOutline};

fn found(text: &str) -> Vec<String> {
	ModuleOutline::of(text)
		.item_list
		.into_iter()
		.map(|item| {
			let mut shown = String::new();
			for folder in &item.folder_list {
				match folder {
					InlineModule::Name(name) => write!(shown, "{name}/"),
					InlineModule::Path(path) => write!(shown, "<{path}>/"),
				}
				.unwrap();
			}
			shown.push_str(&item.name);
			if let Some(path) = item.path {
				write!(shown, " = {path}").unwrap();
			}
			for path in item.conditional_path_list {
				write!(shown, " | {path}").unwrap();
			}
			shown
		})
		.collect()
}

#[test]
fn module_items_are_the_ones_rustfmt_follows() {
	for (text, expected) in [
		(
			"mod a; pub mod b; pub(crate) mod c; pub(in super::x) mod d;",
			&["a", "b", "c", "d"][..],
		),
		("mod r#type;", &["type"]),
		("#[cfg(windows)] mod a;", &["a"]),
		(
			"mod a { mod b; mod c { mod d; } } mod e;",
			&["a/b", "a/c/d", "e"],
		),
		(
			"#[path = \"x/y.rs\"] #[macro_use] pub mod a;",
			&["a = x/y.rs"],
		),
		("#[path = r\"x.rs\"] pub(crate) mod a;", &["a = x.rs"]),
		("#[path = \"z.rs\"] fn f() {} mod a;", &["a"]),
		("#[path = \"z.rs\"] use b; mod a;", &["a"]),
		("#[path = \"x\"] mod a { mod b; }", &["<x>/b"]),
		(
			"mod a { //! doc\n#![allow(z)] #![path = \"x\"] mod b; } mod c;",
			&["<x>/b", "c"],
		),
		(
			"#[path = \"o\"] mod a { #![path = \"x\"] mod b; }",
			&["<o>/b"],
		),
		(
			"#[cfg_attr(unix, path = \"u.rs\")] #[cfg_attr(all(windows, x), path = \"w.rs\")] mod a;",
			&["a | u.rs | w.rs"],
		),
		(
			"#[cfg_attr(a, cfg_attr(b, path = \"c.rs\"))] mod a;",
			&["a | c.rs"],
		),
		(
			"#[cfg_attr(unix, path = \"u.rs\")] #[path = \"p.rs\"] mod a;",
			&["a = p.rs | u.rs"],
		),
		("const A: [u8; 2] = [{ 1 }, 2]; mod a;", &["a"]),
		(
			"static S: &str = \"mod x;\"; /* mod y; */ // mod z;\nmod a;",
			&["a"],
		),
	] {
		assert_eq!(found(text), expected, "{text}");
	}
}

#[test]
fn block_that_is_no_module_hides_its_modules() {
	for text in [
		"fn f() { mod a; }",
		"macro_rules! m { () => { mod a; } }",
		"m! { mod a; }",
		"m!(mod a;);",
		"macro_rules! cfg_if { () => { mod a; } }",
		"::cfg_if::cfg_if! { if #[cfg(a)] { mod a; } }",
		"::cfg_if! { if #[cfg(a)] { mod a; } }",
		"x::cfg_if! { if #[cfg(a)] { mod a; } }",
		"x::cfg_if::m! { if #[cfg(a)] { mod a; } }",
		"mod a",
		"impl X { mod a; }",
		"trait T { fn f() { mod a; } }",
	] {
		assert_eq!(found(text), [""; 0], "{text}");
	}
}

#[test]
fn module_in_a_conditional_macro_is_followed() {
	for (text, expected) in [
		(
			"cfg_if::cfg_if! { if #[cfg(unix)] { mod a; #[path = \"p.rs\"] mod b; } else if #[cfg(any(x, y))] { mod c { mod d; } } else { fn f() { mod n; } mod e; } } mod f;",
			&["a", "b = p.rs", "c/d", "e", "f"][..],
		),
		(
			"cfg_if! { if #[cfg(a)] { cfg_if! { if #[cfg(b)] { mod a; } } } }",
			&[],
		),
		(
			"cfg_if! { if #[cfg(a)] { mod o { cfg_if! { if #[cfg(b)] { mod a; } } } } }",
			&["o/a"],
		),
		("cfg_if! { if x { mod a; } }", &[]),
		(
			"std::cfg_select! { any(unix, windows) => { mod a; } _ => { mod b; } } mod c;",
			&["a", "b", "c"],
		),
		(
			"::std::cfg_select! { unix => { mod a; } _ => { mod b; } } mod c;",
			&["a", "b", "c"],
		),
		("cfg_select! {{ mod a; }}", &[]),
		(
			"#[rustfmt::skip] cfg_if::cfg_if! { if #[cfg(unix)] { mod a; mod b; } } mod c;",
			&["a", "b", "c"],
		),
		(
			"#[path = \"p.rs\"] cfg_select! { unix => { mod a; } }",
			&["a"],
		),
	] {
		assert_eq!(found(text), expected, "{text}");
	}
}

#[test]
fn skipped_module_is_left_out_with_everything_in_it() {
	for (text, expected) in [
		("#[rustfmt::skip] mod a; mod b;", &["b"][..]),
		("#[rustfmt_skip] mod a; mod b;", &["b"]),
		("#[cfg_attr(rustfmt, rustfmt::skip)] mod a; mod b;", &["b"]),
		("#[cfg_attr(rustfmt, x, rustfmt::skip)] mod a;", &["a"]),
		("#[rustfmt::skip] mod a { mod b; } mod c;", &["c"]),
		("mod a { #![rustfmt::skip] mod b; } mod c;", &["c"]),
		("#[rustfmt::skip] fn f() {} mod a;", &["a"]),
	] {
		assert_eq!(found(text), expected, "{text}");
	}
}

#[test]
fn file_tells_that_it_is_skipped() {
	for (text, expected) in [
		("#![rustfmt::skip]", true),
		(
			"//! doc\n#![allow(x)]\n#![cfg_attr(rustfmt, rustfmt_skip)]\nmod a;",
			true,
		),
		("#!/usr/bin/env x\n#![rustfmt::skip]\nmod a;", true),
		("\u{feff}#![rustfmt::skip]", true),
		("\u{feff}#!/usr/bin/env x\n#![rustfmt::skip]", true),
		("#[rustfmt::skip] mod a;", false),
		("#![rustfmt::skip::macros(a)]", false),
		("fn f() { #![rustfmt::skip] }", false),
	] {
		assert_eq!(ModuleOutline::of(text).is_skipped, expected, "{text}");
	}
}

#[test]
fn first_line_for_the_shell_is_no_code() {
	for (text, expected) in [
		(
			"#!/usr/bin/env -S sh -c \"it's\nmod a;\nmod b;",
			&["a", "b"][..],
		),
		("#!/usr/bin/env x", &[]),
		("#![allow(x)] mod a;", &["a"]),
		("#! /* x */ [allow(x)] mod a;", &["a"]),
		("mod a;\n#!/usr/bin/env mod b;", &["a", "b"]),
	] {
		assert_eq!(found(text), expected, "{text}");
	}
}

#[test]
fn text_that_never_ends_is_read_to_its_end() {
	let deep = 5_000;
	for text in [
		"mod a {".repeat(deep),
		"#[".repeat(deep),
		"cfg_if! { if #[cfg(a)] { mod b {".repeat(deep),
		format!("#[{open}] mod a;", open = "cfg_attr(a, ".repeat(deep)),
		"}".repeat(deep),
		"mod \"".repeat(deep),
	] {
		drop(found(&text));
	}
}
