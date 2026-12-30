use std::path::PathBuf;

use crate::test_support::PlainFolder;
use crate::{OpenError, OpenRequest, SettingRequest};

const PLACE: [(&str, &str); 2] = [
	("check.toml", "[check.root]\ncommand = [\"true\"]\n"),
	("dx/check.toml", "[check.inner]\ncommand = [\"true\"]\n"),
];

fn found(place: &PlainFolder, typed: Option<&str>) -> Result<(PathBuf, String), OpenError> {
	let request = OpenRequest {
		setting: SettingRequest {
			typed: typed.map(PathBuf::from),
			..SettingRequest::default()
		},
		..OpenRequest::default()
	};
	place.found(&request).map(|mut setting| {
		let check = setting.project.check_list.remove(0);
		(setting.file.path, check.name)
	})
}

#[test]
fn folder_without_git_is_read_from_the_disk() {
	let place = PlainFolder::new(&PLACE);

	assert_eq!(
		found(&place, None).unwrap(),
		("check.toml".into(), "root".to_owned())
	);
	assert_eq!(
		found(&place, Some("dx/check.toml")).unwrap(),
		("dx/check.toml".into(), "inner".to_owned())
	);
}

#[test]
fn file_that_is_not_there_is_told() {
	let error = found(&PlainFolder::new(&PLACE), Some("gone.toml")).unwrap_err();

	assert_eq!(error.message, "gone.toml does not exist");
	assert_eq!(error.help.as_deref(), Some("check init --config gone.toml"));
}

#[test]
fn file_to_write_is_named_whether_it_is_there_or_not() {
	let place = PlainFolder::new(&[]);
	let asked = |typed: Option<&str>, variable: Option<&str>| {
		place
			.named_file(&SettingRequest {
				is_hook: false,
				typed: typed.map(PathBuf::from),
				variable: variable.map(PathBuf::from),
			})
			.unwrap()
	};

	assert_eq!(asked(None, None), PathBuf::from("check.toml"));
	assert_eq!(asked(None, Some("dx/a.toml")), PathBuf::from("dx/a.toml"));
	assert_eq!(
		asked(Some("./dx/../b.toml"), Some("dx/a.toml")),
		PathBuf::from("b.toml")
	);
	assert_eq!(
		asked(Some("../b.toml"), None),
		place.root().parent().unwrap().join("b.toml")
	);
}

#[test]
fn chosen_file_is_named_without_reading_it() {
	let place = PlainFolder::new(&[("dx/check.toml", "no toml")]);
	let request = |typed: &str| OpenRequest {
		setting: SettingRequest {
			typed: Some(PathBuf::from(typed)),
			..SettingRequest::default()
		},
		..OpenRequest::default()
	};

	assert_eq!(
		place.file(&request("dx/check.toml")).unwrap(),
		PathBuf::from("dx/check.toml")
	);
	assert_eq!(
		place.file(&request("dx")).unwrap_err().help.as_deref(),
		Some("check --config dx/check.toml")
	);
}
