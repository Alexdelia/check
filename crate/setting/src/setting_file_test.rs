use std::path::{Path, PathBuf};

use crate::test_support::sample_load::{load_repository_from, shown};
use crate::{Check, FILE_NAME, Project, SettingError, preset_list};

const CLIPPY: &str = "preset = [\"clippy\"]\n";
const PACKAGE: &str = "[package]\nname = \"a\"\nedition = \"2024\"\n";
const ROOT: &str = "/repository";
const SHARED: &str = "exclude = [\"vendor/\"]\n";

fn loaded(file: &str, file_list: &[(&str, &str)]) -> Result<Project, SettingError> {
	loaded_with(file, file_list, &|path| {
		path.strip_prefix(ROOT).map(Path::to_path_buf).ok()
	})
}

fn loaded_with(
	file: &str,
	file_list: &[(&str, &str)],
	own_path: &dyn Fn(&Path) -> Option<PathBuf>,
) -> Result<Project, SettingError> {
	let whole = [
		file_list,
		&[("Cargo.toml", PACKAGE), ("sub/check.toml", CLIPPY)],
	]
	.concat();
	load_repository_from(file, &whole, preset_list(), own_path)
}

fn only(project: Result<Project, SettingError>) -> Check {
	let mut check_list = project.unwrap().check_list;
	assert_eq!(check_list.len(), 1);
	check_list.remove(0)
}

fn reads(check: &Check, path: &str) -> bool {
	check.input.as_ref().unwrap().selects(Path::new(path))
}

#[test]
fn build_does_not_read_the_files_its_setting_is_made_of() {
	let extended = only(loaded(
		FILE_NAME,
		&[
			(
				FILE_NAME,
				"extend = [\"dx/shared.toml\"]\npreset = [\"clippy\"]\n",
			),
			("dx/shared.toml", SHARED),
			("src/lib.rs", ""),
		],
	));
	for path in ["check.toml", "dx/shared.toml"] {
		assert!(!reads(&extended, path), "{path}");
	}
	for path in ["dx/other.toml", "src/lib.rs", "sub/check.toml"] {
		assert!(reads(&extended, path), "{path}");
	}

	let moved = only(loaded("dx/check.toml", &[("dx/check.toml", CLIPPY)]));
	assert!(!reads(&moved, "dx/check.toml"));
	assert!(reads(&moved, "sub/check.toml"));
}

#[test]
fn file_behind_a_linked_setting_is_no_input_either() {
	let linked = only(loaded_with(
		FILE_NAME,
		&[(FILE_NAME, CLIPPY), ("dx/check.toml", CLIPPY)],
		&|path| (path == Path::new(FILE_NAME)).then(|| PathBuf::from("dx/check.toml")),
	));

	assert!(!reads(&linked, "dx/check.toml"));
}

#[test]
fn setting_a_source_names_stays_an_input() {
	let named = only(loaded(
		FILE_NAME,
		&[
			(
				FILE_NAME,
				"extend = [\"dx/shared.toml\"]\npreset = [\"clippy\"]\n",
			),
			("dx/shared.toml", SHARED),
			("src/lib.rs", "include_str!(\"../dx/shared.toml\")"),
		],
	));
	assert!(reads(&named, "dx/shared.toml"));

	let beside_the_code = only(loaded(
		"src/check.toml",
		&[("src/check.toml", CLIPPY), ("src/lib.rs", "")],
	));
	assert!(reads(&beside_the_code, "src/check.toml"));
}

#[test]
fn setting_that_moves_changes_no_definition() {
	let at_the_root = only(loaded(FILE_NAME, &[(FILE_NAME, CLIPPY)]));
	let moved = only(loaded("dx/check.toml", &[("dx/check.toml", CLIPPY)]));

	assert_eq!(at_the_root.definition(), moved.definition());
}

#[test]
fn absolute_path_into_the_repository_is_refused_with_the_relative_one() {
	let refused = |setting: &str| {
		shown(
			&loaded(
				FILE_NAME,
				&[(FILE_NAME, setting), ("dx/shared.toml", SHARED)],
			)
			.unwrap_err(),
		)
	};
	let told = concat!(
		"path '/repository/dx/shared.toml' lies in this repository\n",
		"  help: write 'dx/shared.toml', relative to the root",
	);

	assert_eq!(
		refused("extend = [\"/repository/dx/shared.toml\"]\n"),
		format!("check.toml:1:11: {told}")
	);
	assert_eq!(
		refused("[check.typos]\nconfig = \"/repository/dx/shared.toml\"\n"),
		format!("check.toml:2:10: {told}")
	);
}

#[test]
fn absolute_path_outside_of_the_repository_is_accepted() {
	let project = loaded(
		FILE_NAME,
		&[
			(FILE_NAME, "extend = [\"/other/shared.toml\"]\n"),
			("/other/shared.toml", CLIPPY),
		],
	)
	.unwrap();

	assert_eq!(
		project.source_list,
		["/other/shared.toml", FILE_NAME].map(PathBuf::from)
	);
}
