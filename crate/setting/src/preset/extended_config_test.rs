use std::path::PathBuf;

use crate::PresetReach;
use crate::preset::test_support::Request;

fn path_list(request: &Request, name: &str) -> Vec<PathBuf> {
	let mut found = request.command(name).config_path_list;
	found.sort();
	found
}

fn paths(list: &[&str]) -> Vec<PathBuf> {
	list.iter().map(PathBuf::from).collect()
}

#[test]
fn ruff_configuration_is_followed_from_its_own_folder() {
	let request = Request::default()
		.file("ruff.toml", "extend = \"dx/base.toml\"\n")
		.file("dx/base.toml", "extend = \"../shared/ruff.toml\"\n")
		.file("shared/ruff.toml", "extend = \"../dx/base.toml\"\n");
	assert_eq!(
		path_list(&request, "ruff"),
		paths(&["dx/base.toml", "shared/ruff.toml"])
	);
	assert_eq!(
		request.format("ruff-format").config_path_list.len(),
		2_usize
	);
	let project = Request::default()
		.file("pyproject.toml", "[tool.ruff]\nextend = \"base.toml\"\n")
		.file("base.toml", "");
	assert_eq!(path_list(&project, "ruff"), paths(&["base.toml"]));
}

#[test]
fn nested_configuration_is_followed_with_a_listing() {
	let request = Request::default()
		.file("a/ruff.toml", "extend = \"../dx/base.toml\"\n")
		.file("dx/base.toml", "");
	assert_eq!(path_list(&request, "ruff"), Vec::<PathBuf>::new());
	assert_eq!(
		path_list(&request.listed(), "ruff"),
		paths(&["dx/base.toml"])
	);
}

#[test]
fn biome_configuration_is_followed_through_its_list() {
	let request = Request::default()
		.config("dx/biome.jsonc")
		.file(
			"dx/biome.jsonc",
			"{\n\t// shared\n\t\"extends\" : [\"./a.json\", \"../b.json\", \"absent.json\"],\n\t\"x\": [\"c.json\"]\n}",
		)
		.file("dx/a.json", "{ \"extends\": \"//\" }")
		.file("b.json", "{}")
		.file("dx/c.json", "{}");
	assert_eq!(
		path_list(&request, "biome"),
		paths(&["b.json", "dx/a.json", "dx/biome.jsonc"])
	);
}

#[test]
fn yamllint_configuration_is_followed_from_where_it_runs() {
	let nested = "{extends: relaxed}";
	for line in [
		"extends: dx/base.yaml\n",
		"{\"extends\": 'dx/base.yaml', rules: {}}",
	] {
		let request = Request::default()
			.config("dx/yamllint.yaml")
			.file("dx/yamllint.yaml", line)
			.file("dx/base.yaml", nested);
		assert_eq!(
			path_list(&request, "yamllint"),
			paths(&["dx/base.yaml", "dx/yamllint.yaml"]),
			"{line}"
		);
	}
	let built_in = Request::default().file(".yamllint", "extends: default\n");
	assert_eq!(path_list(&built_in, "yamllint"), Vec::<PathBuf>::new());
}

#[test]
fn file_of_ignored_names_is_followed_by_yamllint() {
	let request = Request::default()
		.file(
			"dx/yamllint.yaml",
			"extends: base.yaml\nignore-from-file: [.lintignore]\n",
		)
		.config("dx/yamllint.yaml")
		.file(
			"base.yaml",
			"rules:\n  colons:\n    ignore-from-file: old\n",
		)
		.file("old", "")
		.file(".lintignore", "bad.yaml\n");
	assert_eq!(
		path_list(&request, "yamllint"),
		paths(&[".lintignore", "base.yaml", "dx/yamllint.yaml", "old"])
	);
	assert_eq!(request.reach("yamllint"), PresetReach::default());
	let strange = Request::default().file(".yamllint", "ignore-from-file: *place\n");
	assert_eq!(strange.reach("yamllint"), PresetReach::every_file());
}

#[test]
fn gitleaks_configuration_is_followed() {
	let request = Request::default()
		.file(
			".gitleaks.toml",
			"[extend]\nuseDefault = false\npath = \"dx/base.toml\"\n",
		)
		.file("dx/base.toml", "");
	assert_eq!(
		path_list(&request, "gitleaks"),
		paths(&[".gitleaks.toml", "dx/base.toml"])
	);
}
