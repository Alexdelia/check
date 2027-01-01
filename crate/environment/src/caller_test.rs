use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::Caller;

fn caller(variable_list: &[(&str, &str)]) -> Caller {
	Caller {
		directory: PathBuf::from("/work"),
		variable_map: variable_list
			.iter()
			.map(|&(name, value)| (name.into(), value.into()))
			.collect(),
		..Caller::default()
	}
}

fn search_path(variable_list: &[(&str, &str)]) -> Vec<PathBuf> {
	caller(variable_list).search_path()
}

#[test]
fn only_absolute_entries_stay_in_their_order() {
	assert_eq!(
		search_path(&[("PATH", "/b:bin:.::/a:/b")]),
		[Path::new("/b"), Path::new("/a"), Path::new("/b")]
	);
	assert_eq!(search_path(&[]), Vec::<PathBuf>::new());
	assert_eq!(search_path(&[("PATH", "")]), Vec::<PathBuf>::new());
}

#[test]
fn folders_git_adds_for_a_hook_are_left_out() {
	assert_eq!(
		search_path(&[
			("GIT_EXEC_PATH", "/own/git"),
			(
				"PATH",
				"/own/git/:/s/git/libexec/git-core:/a:/x/my-libexec/git-core"
			),
		]),
		[Path::new("/a"), Path::new("/x/my-libexec/git-core")]
	);
}

#[test]
fn wrapper_entry_leaves_once_and_from_the_end() {
	assert_eq!(
		search_path(&[
			("CHECK_WRAPPER_PATH", "/s/git/bin:/s/bash/bin:/absent"),
			("PATH", "/s/git/bin:/a:/s/git/bin:/s/bash/bin"),
		]),
		[Path::new("/s/git/bin"), Path::new("/a")]
	);
}

#[test]
fn debug_text_names_variables_without_their_value() {
	let mut held = caller(&[("API_TOKEN", "hunter2")]);
	assert_eq!(held.variable("API_TOKEN"), Some(OsStr::new("hunter2")));
	drop(
		held.variable_map
			.insert(OsString::from("OTHER"), OsString::from("hunter3")),
	);
	let text = format!("{held:?}");
	assert!(text.contains("API_TOKEN"));
	assert!(!text.contains("hunter"));
}
