use std::path::PathBuf;

use crate::pinned_program::pinned_program;
use crate::test_support::PlainFolder;

#[test]
fn first_executable_of_the_search_path_is_pinned() {
	let place = PlainFolder::new(&[("text/check", ""), ("folder/check/a", "")]);
	let running = place.program("home/check");
	let first = place.program("one/check");
	drop(place.program("two/check"));
	let path_list: Vec<PathBuf> = ["gone", "text", "folder", "one", "two"]
		.map(|name| place.path(name))
		.into();

	assert_eq!(pinned_program(&running, &path_list), Some(first));
	assert_eq!(pinned_program(&running, &path_list[..3]), None);
	assert_eq!(pinned_program(&running, &["one".into()]), None);
}

#[test]
fn program_that_is_running_is_not_pinned_through_links_or_its_wrapper() {
	let place = PlainFolder::new(&[]);
	let running = place.program("store/bin/.check-wrapped");
	drop(place.program("store/bin/check"));
	drop(place.program("joined/bin/check"));
	place.link(
		"joined/bin/.check-wrapped",
		"../../store/bin/.check-wrapped",
	);
	place.link("profile", "store/bin");

	for folder in ["store/bin", "profile", "joined/bin"] {
		assert_eq!(pinned_program(&running, &[place.path(folder)]), None);
	}
	let direct = place.path("store/bin/check");
	assert_eq!(pinned_program(&direct, &[place.path("profile")]), None);
}
