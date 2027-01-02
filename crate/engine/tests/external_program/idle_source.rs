use crate::cargo_project::cargo_project;

const CLIPPY: &str = "preset = [\"clippy\"]\n";
const GATED: &str = "#[cfg(feature = \"extra\")]\nmod gated;\n";

#[test]
fn touched_file_that_nothing_compiles_is_ko_also_from_the_store() {
	let project = cargo_project(CLIPPY);
	project.write("src/lib.rs", GATED);
	project.write("src/gated.rs", "const A: u8 = \"\";\n");
	project.write(
		"Cargo.toml",
		"[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[features]\nextra = []\n",
	);
	project.write("tests/sample.rs", "");
	let first = project.shown(&["run"]);

	assert!(
		first.contains("error: compiled by nothing: src/gated.rs"),
		"{first}"
	);
	assert!(
		first.contains("input = [\"**\", \"!src/gated.rs\"] in a cargo check"),
		"{first}"
	);
	let second = project.shown(&["run"]);
	assert!(
		second.contains("compiled by nothing: src/gated.rs"),
		"{first}\n{second}"
	);
	assert_eq!(project.code(&["run"]), 1_i32);
}

#[test]
fn file_that_the_check_excludes_or_another_platform_compiles_is_no_failure() {
	let project = cargo_project("[check.clippy]\ninput = [\"!src/gated.rs\"]\n");
	project.write(
		"src/lib.rs",
		&format!("#[cfg(windows)]\nmod other;\n{GATED}"),
	);
	project.write("src/gated.rs", "");
	project.write("src/other.rs", "");
	project.write(
		"Cargo.toml",
		"[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[features]\nextra = []\n",
	);
	project.write("tests/sample.rs", "");
	let shown = project.shown(&["run", "full"]);

	assert!(shown.contains("exit Some(0)"), "{shown}");
}

#[test]
fn exclude_of_a_check_by_folder_hides_an_idle_file_only_with_its_folder() {
	let setting = "[check.clippy]\nmarker = \"Cargo.toml\"\n";
	for (global, exclude, is_told) in [
		("", "", true),
		("", "exclude = [\"one/src/gated.rs\"]\n", true),
		("exclude = [\"one/src/gated.rs\"]\n", "", false),
		("", "exclude = [\"one/\"]\n", false),
	] {
		let project = cargo_project(&format!("{global}{setting}{exclude}"));
		project.write(
			"Cargo.toml",
			"[workspace]\nmembers = [\"one\"]\nresolver = \"3\"\n",
		);
		project.write(
			"one/Cargo.toml",
			"[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[features]\nextra = []\n",
		);
		project.write("one/src/lib.rs", GATED);
		project.write("one/src/gated.rs", "");
		let shown = project.shown(&["run", "full"]);

		assert_eq!(
			shown.contains("compiled by nothing: one/src/gated.rs"),
			is_told,
			"{exclude} {shown}"
		);
		assert_eq!(
			shown.ends_with("exit Some(1)\n"),
			is_told,
			"{exclude} {shown}"
		);
	}
}

#[test]
fn check_that_did_not_run_leaves_the_question_open() {
	let project = cargo_project("preset = [\"clippy\", \"test\"]\n");
	project.write("src/lost.rs", "");

	assert_eq!(project.code(&["run", "full", "--name", "clippy"]), 0_i32);
	assert_eq!(project.code(&["run"]), 1_i32);
}
