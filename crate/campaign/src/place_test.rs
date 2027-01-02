use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::PathBuf;

use crate::place::{EnvironmentMap, Place};

#[test]
fn a_folder_of_the_project_goes_before_the_inherited_path() {
	let inherited = EnvironmentMap::from([("PATH".into(), "/usr/bin:/bin".into())]);
	let added = BTreeMap::from([("PATH".to_owned(), "{root}/.tool:{path}".to_owned())]);
	let place = Place::new(
		PathBuf::from("/walk/check"),
		&inherited,
		&added,
		&[PathBuf::from("/start")],
	);
	assert_eq!(
		place.environment.get(OsStr::new("PATH")),
		Some(&"/start:/walk/check/repo/.tool:/usr/bin:/bin".into())
	);
}
