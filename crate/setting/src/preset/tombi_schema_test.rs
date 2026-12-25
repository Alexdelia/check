use std::path::PathBuf;

use crate::PresetReach;
use crate::preset::test_support::Request;

fn followed(request: &Request) -> Vec<PathBuf> {
	let mut found = request.command("tombi").config_path_list;
	found.sort();
	let mut formatted = request.format("tombi-format").config_path_list;
	formatted.sort();
	assert_eq!(found, formatted);
	found
}

fn paths(list: &[&str]) -> Vec<PathBuf> {
	list.iter().map(PathBuf::from).collect()
}

#[test]
fn schema_named_by_a_configuration_is_an_input() {
	for (config, text) in [
		(
			"tombi.toml",
			"[[schemas]]\npath = \"dx/a.json\"\ninclude = [\"b.toml\"]\n",
		),
		("tombi.toml", "schema.catalog.paths = [\"./dx/a.json\"]\n"),
		("tombi.toml", "schema.catalog.path = \"dx/a.json\"\n"),
		(
			"pyproject.toml",
			"[[tool.tombi.schemas]]\npath = \"dx/a.json\"\n",
		),
		(".config/tombi.toml", "[[schemas]]\npath = \"dx/a.json\"\n"),
	] {
		let request = Request::default()
			.file(config, text)
			.file("dx/a.json", "{}");
		assert_eq!(followed(&request), paths(&["dx/a.json"]), "{text}");
	}
}

#[test]
fn schema_is_followed_through_each_reference() {
	let request = Request::default()
		.file("tombi.toml", "extends = [\"dx/tombi.toml\"]\n")
		.file("dx/tombi.toml", "[[schemas]]\npath = \"a.json\"\n")
		.file(
			"dx/a.json",
			r##"{ "x": [{ "$ref": "./b.json#/a" }, { "$ref": "#/c" }, { "$ref": "https://a.b/c.json" }] }"##,
		)
		.file("dx/b.json", "{}");
	assert_eq!(
		followed(&request),
		paths(&["dx/a.json", "dx/b.json", "dx/tombi.toml"])
	);
}

#[test]
fn schema_named_by_a_judged_file_is_an_input() {
	let request = Request::default()
		.file("app/a.toml", "# a\n#:schema ../b.json\nc = 1\n")
		.file("b.json", "{}")
		.file("late.toml", "c = 1\n#:schema late.json\n")
		.file("late.json", "{}")
		.listed();
	assert_eq!(followed(&request), paths(&["b.json"]));
}

#[test]
fn configuration_that_cannot_be_read_makes_every_file_an_input() {
	for (path, text) in [("tombi.toml", "a = = 1"), ("a.json", "{ broken")] {
		let request = Request::default()
			.file("tombi.toml", "[[schemas]]\npath = \"a.json\"\n")
			.file(path, text);
		for name in ["tombi", "tombi-format"] {
			assert_eq!(request.reach(name), PresetReach::every_file(), "{text}");
		}
	}
}

#[test]
fn lint_of_a_manifest_reads_the_others() {
	let request = Request::default();
	assert_eq!(
		request.reach("tombi").input_list,
		["Cargo.toml", "pyproject.toml"]
	);
	assert_eq!(request.command("tombi").listing, ["**"]);
	assert_eq!(request.reach("tombi-format"), PresetReach::default());
}
