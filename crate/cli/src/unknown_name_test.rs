use std::fs;
use std::path::{Path, PathBuf};

use workspace::SettingFile;

use crate::test_support::failure_help::failure_help;
use crate::unknown_name::{KnownName, unknown_name, unknown_skip};

fn owned(name_list: &[&str]) -> Vec<String> {
	name_list.iter().map(|&name| name.to_owned()).collect()
}

fn known(name_list: &[&str], directory: &Path) -> KnownName {
	KnownName {
		check_list: owned(name_list),
		directory: directory.to_path_buf(),
		disabled_list: owned(&["quiet"]),
		file: SettingFile::default(),
		typed: None,
	}
}

fn help(name_list: &[&str], file_list: &[&str]) -> Option<String> {
	let folder = tempfile::tempdir().expect("no temporary folder");
	for name in file_list {
		fs::write(folder.path().join(name), "").expect("no file");
	}
	unknown_name(
		&owned(name_list),
		&known(&["clippy", "typos"], folder.path()),
	)
	.map(|failure| failure_help(&failure))
}

#[test]
fn a_known_name_is_fine() {
	assert_eq!(help(&["clippy", "typos"], &["typos"]), None);
}

#[test]
fn a_check_that_is_turned_off_says_how_to_turn_it_on() {
	let folder = Path::new("nowhere");
	let known = known(&["clippy"], folder);

	let failure = unknown_name(&owned(&["quiet"]), &known).unwrap();

	assert_eq!(failure.message, "'quiet' is turned off");
	assert_eq!(
		failure_help(&failure),
		"set enable = true for [check.quiet] in check.toml"
	);
	for (option, variable) in [(["quiet"].as_slice(), [].as_slice()), (&[], &["quiet"])] {
		assert!(unknown_skip(&owned(option), &owned(variable), &known).is_none());
	}
}

#[test]
fn a_near_name_is_offered() {
	assert_eq!(
		help(&["clipy"], &[]).as_deref(),
		Some("did you mean clippy? every name: check list")
	);
}

#[test]
fn a_near_command_is_offered() {
	assert_eq!(
		help(&["reprot"], &[]).as_deref(),
		Some("did you mean report? every name: check list")
	);
}

#[test]
fn a_preset_that_is_not_used_says_where_to_add_it() {
	assert_eq!(
		help(&["shellcheck"], &[]).as_deref(),
		Some("a preset has this name: add it to preset in check.toml")
	);
}

#[test]
fn a_far_name_is_sent_to_the_list() {
	assert_eq!(
		help(&["zzzzzz"], &[]).as_deref(),
		Some("every name: check list")
	);
}

#[test]
fn a_path_is_sent_to_its_option() {
	assert_eq!(
		help(&["a.rs", "src/b.rs"], &["a.rs"]).as_deref(),
		Some("check --file a.rs --file src/b.rs")
	);
}

#[test]
fn an_unknown_skip_says_where_it_came_from() {
	let name_list = owned(&["clippy"]);
	let known = known(&["clippy"], Path::new("."));
	let by_option = unknown_skip(&owned(&["clipy"]), &[], &known).expect("accepted");
	assert_eq!(by_option.message, "no check is named 'clipy'");
	let by_variable = unknown_skip(&[], &owned(&["clipy"]), &known).expect("accepted");
	assert_eq!(
		by_variable.message,
		"no check is named 'clipy', given by CHECK_SKIP"
	);
	assert!(unknown_skip(&name_list, &name_list, &known).is_none());
}

#[test]
fn a_given_file_is_repeated() {
	let mut known = known(&["clippy"], Path::new("."));
	known.file.path = PathBuf::from("dx/check.toml");
	known.typed = Some(PathBuf::from("dx/check.toml"));
	let help =
		|name: &str| unknown_name(&owned(&[name]), &known).map(|failure| failure_help(&failure));
	assert_eq!(
		help("zzzzzz").as_deref(),
		Some("every name: check list --config dx/check.toml")
	);
	assert_eq!(
		help("shellcheck").as_deref(),
		Some("a preset has this name: add it to preset in dx/check.toml")
	);
}
