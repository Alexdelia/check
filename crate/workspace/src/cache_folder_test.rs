use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use environment::Caller;

use crate::CacheFolder;
use crate::open_error::OpenErrorKind;
use crate::test_support::PlainFolder;

fn found(variable_list: &[(&str, &str)]) -> Option<PathBuf> {
	let variable_map: BTreeMap<OsString, OsString> = variable_list
		.iter()
		.map(|(name, value)| ((*name).into(), (*value).into()))
		.collect();
	CacheFolder::find(&Caller {
		directory: PathBuf::new(),
		variable_map,
		..Caller::default()
	})
	.unwrap()
	.map(|cache| cache.root().to_path_buf())
}

#[test]
fn first_absolute_variable_gives_the_folder() {
	let home = ("HOME", "/home/me");
	let xdg = ("XDG_CACHE_HOME", "/xdg");

	assert_eq!(found(&[home]), Some("/home/me/.cache/check".into()));
	assert_eq!(found(&[home, xdg]), Some("/xdg/check".into()));
	assert_eq!(
		found(&[home, xdg, ("CHECK_CACHE_DIR", "/own/")]),
		Some("/own".into())
	);
}

#[test]
fn empty_value_and_relative_shared_folder_count_as_unset() {
	let home = ("HOME", "/home/me");

	for value in ["", "cache", "./cache"] {
		assert_eq!(
			found(&[home, ("CHECK_CACHE_DIR", ""), ("XDG_CACHE_HOME", value)]),
			Some("/home/me/.cache/check".into())
		);
	}
	assert_eq!(found(&[("HOME", "")]), None);
}

#[test]
fn relative_folder_of_its_own_is_a_usage_error_that_names_it() {
	for value in ["cache", "./cache", "~/cache"] {
		let error = CacheFolder::find(&Caller {
			directory: PathBuf::new(),
			variable_map: BTreeMap::from([
				("CHECK_CACHE_DIR".into(), value.into()),
				("HOME".into(), "/home/me".into()),
			]),
			..Caller::default()
		})
		.unwrap_err();
		assert_eq!(error.kind, OpenErrorKind::Usage);
		assert_eq!(
			error.message,
			format!("CHECK_CACHE_DIR is not an absolute path: {value}")
		);
	}
}

#[test]
fn folder_of_a_repository_follows_its_real_path() {
	let place = PlainFolder::new(&[("one/a", ""), ("two/a", "")]);
	place.link("link", "one");
	let cache = CacheFolder::new("/cache".into());

	let one = cache.repository(&place.path("one"));

	assert_eq!(cache.repository(&place.path("link")), one);
	assert_ne!(cache.repository(&place.path("two")), one);
	assert_eq!(one.id.to_string().len(), 32);
	assert_eq!(
		one.root(),
		Path::new("/cache/repository").join(one.id.to_string())
	);
	assert_eq!(cache.slot(), Path::new("/cache/slot"));
	assert_eq!(cache.verdict(), Path::new("/cache/verdict"));
	assert!(!Path::new("/cache/repository").exists());
}
