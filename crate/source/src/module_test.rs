use crate::{Code, Module};

fn module(condition_list: &[&str], name_list: &[&str], path_list: &[&str]) -> Module {
	let owned = |list: &[&str]| list.iter().map(|text| (*text).to_owned()).collect();
	Module {
		condition_list: owned(condition_list),
		is_in_macro: false,
		name_list: owned(name_list),
		path_list: owned(path_list),
	}
}

#[test]
fn declared_module_knows_its_conditions_and_the_modules_around_it() {
	for (text, expected) in [
		("pub(crate) mod a;", module(&[], &["a"], &[])),
		(
			"#[cfg(windows)] #[allow(dead_code)] pub mod a;",
			module(&["cfg", "windows"], &["a"], &[]),
		),
		(
			"#[cfg(unix)] fn f() { g(); } mod a;",
			module(&[], &["a"], &[]),
		),
		(
			"#[cfg(target_os = \"macos\")] mod b { fn f() {} mod a; }",
			module(&["cfg", "target_os"], &["b", "a"], &[]),
		),
		(
			"cfg_if! { if #[cfg(unix)] { use a; } else { mod a; } }",
			module(&["cfg", "unix"], &["a"], &[]),
		),
		(
			"#![cfg(windows)] #![allow(dead_code)] mod a;",
			module(&["cfg", "windows"], &["a"], &[]),
		),
		(
			"mod b { #![cfg(windows)] mod a; }",
			module(&["cfg", "windows"], &["b", "a"], &[]),
		),
		(
			"mod b { #![cfg(windows)] } mod a;",
			module(&[], &["a"], &[]),
		),
		(
			"#![cfg_attr(docsrs, feature(doc_cfg))] mod a;",
			module(&[], &["a"], &[]),
		),
		(
			"#[cfg_attr(windows, path = \"b.rs\")] mod a;",
			module(&["cfg_attr", "windows"], &["a"], &["b.rs"]),
		),
	] {
		assert_eq!(
			Code::of(text).module_search().declared_list,
			[expected],
			"{text}"
		);
	}
}

#[test]
fn text_and_blocks_declare_no_module() {
	for text in ["// mod a;", "\"mod a;\"", "mod a { }", "mod a", "}}} else"] {
		assert_eq!(Code::of(text).module_search().declared_list, [], "{text}");
	}
}

#[test]
fn module_inside_a_macro_is_marked_and_the_next_one_is_not() {
	for text in [
		"cfg_windows! { mod a; } mod b;",
		"cfg_windows!(mod a;); mod b;",
		"macro_rules! windows { ($x:tt) => { mod a; }; } mod b;",
	] {
		let found = Code::of(text).module_search();
		let marked_list: Vec<(&str, bool)> = found
			.declared_list
			.iter()
			.map(|module| (module.name_list[0].as_str(), module.is_in_macro))
			.collect();

		assert_eq!(marked_list, [("a", true), ("b", false)], "{text}");
		assert!(!found.named_by_macro, "{text}");
	}
}

#[test]
fn macro_that_takes_the_name_of_a_module_makes_each_word_a_possible_one() {
	let found = Code::of("macro_rules! on { ($m:ident) => { mod $m; }; } mod in_it { on!(a); }")
		.module_search();

	assert!(found.named_by_macro);
	assert!(
		found
			.possible_list
			.iter()
			.any(|module| module.name_list == ["in_it", "a"])
	);
}
