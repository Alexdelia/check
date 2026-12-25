use std::path::Path;

use crate::FILE_NAME;
use crate::test_support::sample_load::load_repository;

const DECLARING: &str = "fn main() {\n\tprintln!(\"cargo::rerun-if-changed=x.txt\");\n}\n";
const PACKAGE: &str = "[package]\nname = \"a\"\n";

fn reads_note(name: &str, file_list: &[(&str, &str)]) -> bool {
	let setting = format!("[check.{name}]\n");
	let shared_list = [(FILE_NAME, setting.as_str()), ("NOTE.md", "")];
	let check = load_repository(&[&shared_list, file_list].concat())
		.unwrap()
		.check_list
		.remove(0);
	check.input.unwrap().selects(Path::new("NOTE.md"))
}

fn assert_read(file_list: &[(&str, &str)], is_read: bool) {
	for name in ["clippy", "doctest", "rustdoc"] {
		assert_eq!(reads_note(name, file_list), is_read, "{name} {file_list:?}");
	}
}

#[test]
fn build_script_that_declares_what_it_reads_hides_nothing() {
	let with_script = |text| [("a/Cargo.toml", PACKAGE), ("a/build.rs", text)];
	assert_read(&with_script(DECLARING), false);
	for text in [
		"fn main() {}",
		"println!(\"cargo::rerun-if-changed=x\"); fs::read_dir(\".\")",
		"println!(\"cargo::rerun-if-changed={path}\")",
	] {
		assert_read(&with_script(text), true);
	}
	let other = "[package]\nname = \"a\"\nbuild = \"make.rs\"\n";
	assert_read(&[("a/Cargo.toml", other), ("a/make.rs", "")], true);
	assert_read(&[("a/Cargo.toml", other), ("a/make.rs", DECLARING)], false);
}

#[test]
fn file_that_is_no_build_script_counts_for_nothing() {
	let without = "[package]\nname = \"a\"\nbuild = false\n";
	assert_read(&[("a/Cargo.toml", without), ("a/build.rs", "")], false);
	assert_read(&[("a/Cargo.toml", PACKAGE), ("a/src/build.rs", "")], false);
}

#[test]
fn proc_macro_may_read_every_file() {
	for library in [
		"proc-macro = true",
		"proc_macro = true",
		"crate-type = [\"proc-macro\"]",
	] {
		let manifest = format!("{PACKAGE}[lib]\n{library}\n");
		assert_read(&[("a/Cargo.toml", &manifest)], true);
	}
}

#[test]
fn only_the_check_of_the_examples_runs_them() {
	let file_list = [
		("a/Cargo.toml", PACKAGE),
		(
			"a/src/lib.rs",
			"/// ```\n/// std::fs::read_dir(\".\");\n/// ```\n",
		),
	];
	assert!(reads_note("doctest", &file_list));
	assert!(!reads_note("clippy", &file_list));
	let outside = [
		("a/Cargo.toml", PACKAGE),
		("a/src/lib.rs", "fn f() { std::fs::read_dir(\".\"); }"),
	];
	assert_read(&outside, false);
}

#[test]
fn example_beside_a_library_that_hides_what_it_reads_reads_every_document() {
	const EXAMPLE: &str = "/// ```\n/// a::shown();\n/// ```\npub fn shown() {}\n";
	for hidden in [
		"fs::read_to_string(format!(\"{root}/{name}\"))",
		"fs::read_to_string(root.join(\"NO\").with_extension(\"md\"))",
		"File::open(path)",
		"root.parent()",
		"env::var(\"NOTE\")",
		"/// ```\n/// std::fs::read(name);\n/// ```",
		"/** ```\n * std::fs::read(name);\n * ``` */",
		"#[doc = \"```\\nstd::fs::read(name);\\n```\"]",
	] {
		let file_list = [
			("a/Cargo.toml", PACKAGE),
			("a/src/lib.rs", EXAMPLE),
			("a/src/part.rs", hidden),
		];
		assert!(reads_note("doctest", &file_list), "{hidden}");
		assert!(!reads_note("clippy", &file_list), "{hidden}");
	}
	assert_read(
		&[("a/Cargo.toml", PACKAGE), ("a/src/lib.rs", EXAMPLE)],
		false,
	);
}

#[test]
fn document_with_a_name_that_no_literal_tells_is_an_input() {
	for hidden in [
		"#![doc = include_str!(concat!(\"../NO\", \"TE.md\"))]",
		"#![doc = include_str!(concat!(\"../\", $name, \".md\"))]",
		"#![doc = include_str!(\"../NOTE\\x2emd\")]",
		"#![doc = page!(\"NOTE\")]",
		"#![cfg_attr(all(), doc = page!())]",
		"const PAGE: &[u8] = include_bytes!($path);",
	] {
		assert_read(&[("a/Cargo.toml", PACKAGE), ("a/src/lib.rs", hidden)], true);
	}
}

#[test]
fn build_script_that_reads_a_name_it_builds_hides_it() {
	for read in [
		"fs::read_to_string(path)",
		"File::open(&path)",
		"include_str!($path)",
		"Command::new(\"cat\")",
	] {
		let text = format!("println!(\"cargo::rerun-if-changed=x\"); {read}");
		assert_read(&[("a/Cargo.toml", PACKAGE), ("a/build.rs", &text)], true);
	}
}
