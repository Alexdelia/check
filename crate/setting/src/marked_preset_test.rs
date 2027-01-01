use std::path::Path;

use crate::test_support::sample_load::{load_repository, shown};
use crate::{Check, FILE_NAME};

const FILE_LIST: [&str; 6] = [
	"one/Cargo.toml",
	"one/a.py",
	"one/pyproject.toml",
	"two/Cargo.toml",
	"two/a.py",
	"two/pyproject.toml",
];

fn checked(setting: &str) -> Result<Check, String> {
	let mut file_list = vec![(FILE_NAME, setting)];
	file_list.extend(FILE_LIST.map(|name| (name, "")));
	load_repository(&file_list)
		.map(|mut project| project.check_list.remove(0))
		.map_err(|error| shown(&error))
}

#[test]
fn exclude_takes_a_folder_of_a_preset_with_a_marker_away() {
	for (preset, marker) in [
		("clippy", "Cargo.toml"),
		("doctest", "Cargo.toml"),
		("machete", "Cargo.toml"),
		("ty", "pyproject.toml"),
	] {
		let text = format!("[check.{preset}]\nmarker = \"{marker}\"\nexclude = [\"two/\"]\n");
		let check = checked(&text).unwrap();
		let folder_list: Vec<&Path> = check.folder_set.iter().map(AsRef::as_ref).collect();
		assert_eq!(folder_list, [Path::new("one")], "{preset}");
		assert!(check.own_exclude.excludes(Path::new("two/a.py")));
		assert!(!check.own_exclude.excludes(Path::new("one/README.md")));
		let input = check.input.unwrap();
		assert!(input.selects(&Path::new("two").join(marker)), "{preset}");
	}
}

#[test]
fn preset_without_a_marker_says_what_to_write_instead_of_exclude() {
	assert_eq!(
		checked("[check.ty]\nexclude = [\"two/\"]\n").unwrap_err(),
		"check.toml:2:1: 'exclude' has no meaning on 'ty', it judges the whole project\n  help: leave files out of its input: input = [\"!two/\"]"
	);
}

#[test]
fn file_on_a_preset_with_a_marker_points_to_exclude() {
	assert_eq!(
		checked("[check.ty]\nmarker = \"pyproject.toml\"\nfile = [\"one/\"]\n").unwrap_err(),
		"check.toml:3:1: key 'file' has no meaning on 'ty', which gives 1 verdict per folder\n  help: take folders away with 'exclude', add files it reads with 'input'"
	);
}

#[test]
fn preset_for_tests_takes_no_marker() {
	for preset in ["coverage", "test"] {
		let text = format!("[check.{preset}]\nmarker = \"Cargo.toml\"\n");
		assert_eq!(
			checked(&text).unwrap_err(),
			format!(
				"check.toml:2:1: key 'marker' has no meaning on the preset '{preset}'\n  help: write 1 check per folder, each with 'preset' and 'directory'"
			)
		);
	}
}
