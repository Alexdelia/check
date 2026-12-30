use std::path::PathBuf;

use crate::test_support::formatted_sample::{package, sample};

fn found(rest: &str, path_list: &[&str]) -> Vec<String> {
	let manifest = package(rest);
	let mut file_list = vec![("Cargo.toml", manifest.as_str())];
	file_list.extend(path_list.iter().map(|path| (*path, "")));
	sample(&file_list)
		.found()
		.unwrap()
		.into_iter()
		.map(|shown| shown.trim_end_matches(" 2015").to_owned())
		.collect()
}

#[test]
fn first_edition_finds_nothing_beside_a_given_target() {
	assert_eq!(
		found(
			"[[bin]]\nname = \"tool\"\n[[test]]\nname = \"a\"\n",
			&[
				"examples/e.rs",
				"src/bin/other.rs",
				"src/main.rs",
				"src/tool.rs",
				"tests/a.rs",
				"tests/b.rs",
			]
		),
		["examples/e.rs", "src/tool.rs", "tests/a.rs"]
	);
}

#[test]
fn first_edition_has_a_library_named_after_itself() {
	assert_eq!(
		found(
			"[lib]\nname = \"foo\"\n",
			&["examples/e.rs", "src/foo.rs", "src/p.rs"]
		),
		["examples/e.rs", "src/foo.rs"]
	);
	assert_eq!(found("[lib]\n", &["src/foo.rs", "src/p.rs"]), ["src/p.rs"]);
	assert_eq!(
		found("[lib]\nname = \"foo\"\n", &["src/foo.rs", "src/lib.rs"]),
		["src/lib.rs"]
	);
}

#[test]
fn program_of_the_first_edition_beside_a_library_is_the_main_file() {
	let given = "[[bin]]\nname = \"one\"\n[[bench]]\nname = \"be\"\npath = \"src/be.rs\"\n";
	assert_eq!(
		found(
			given,
			&[
				"src/be.rs",
				"src/bench.rs",
				"src/lib.rs",
				"src/main.rs",
				"src/one.rs"
			]
		),
		["src/be.rs", "src/lib.rs", "src/main.rs"]
	);
	assert_eq!(
		found(
			"[[bin]]\nname = \"one\"\n",
			&["src/bin/main.rs", "src/lib.rs", "src/one.rs"]
		),
		["src/bin/main.rs", "src/lib.rs"]
	);
}

#[test]
fn only_a_bench_with_the_name_of_the_old_file_takes_it() {
	assert_eq!(
		found(
			"[[bench]]\nname = \"bench\"\n",
			&["src/bench.rs", "src/lib.rs", "src/unused.rs"]
		),
		["src/bench.rs", "src/lib.rs"]
	);
}

#[test]
fn package_cargo_refuses_keeps_every_file() {
	let path_list = ["any/where.rs", "examples/e.rs", "src/bench.rs"];
	for given in ["[lib]\nname = \"foo\"\n", "[[bin]]\nname = \"foo\"\n"] {
		assert_eq!(found(given, &path_list), path_list, "{given}");
		let newer = format!("edition = \"2021\"\n{given}");
		assert_eq!(found(&newer, &path_list).len(), 3, "{given}");
	}
}

#[test]
fn other_target_without_a_file_is_skipped_as_cargo_does() {
	for given in [
		"[[bench]]\nname = \"be\"\n",
		"[[test]]\nname = \"foo\"\n",
		"[[bin]]\nname = \"foo\"\npath = \"gone.rs\"\n",
		"[[bin]]\nname = \"foo\"\npath = \"../foo.rs\"\n",
	] {
		assert_eq!(
			found(given, &["any/where.rs", "examples/e.rs", "src/bench.rs"]),
			["examples/e.rs"],
			"{given}"
		);
	}
}

#[test]
fn folder_named_like_a_source_is_a_target() {
	assert_eq!(
		found("", &["examples/a.rs/main.rs", "examples/a.rs/other.rs"]),
		["examples/a.rs/main.rs"]
	);
}

#[test]
fn ignored_target_leads_to_its_modules() {
	let manifest = package("");
	let mut tree = sample(&[
		("Cargo.toml", &manifest),
		("src/tracked.rs", ""),
		("src/unused.rs", ""),
	]);
	tree.unlisted_map = [(PathBuf::from("src/main.rs"), "mod tracked;".to_owned())].into();
	assert_eq!(tree.found().unwrap(), ["src/tracked.rs 2015"]);
}
