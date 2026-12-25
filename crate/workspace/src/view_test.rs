use std::path::Path;

use tree::DraftLedger;

use crate::View;
use crate::disk_listing::disk_listing;
use crate::followed_link::read_followed;
use crate::test_support::{PlainFolder, disk_view};

fn text(view: &View<'_>, path: &str) -> Option<String> {
	view.read(Path::new(path))
		.unwrap()
		.map(|content| String::from_utf8(content).unwrap())
}

#[test]
fn listed_ignored_absent_and_outside_file_are_told_apart() {
	let place = PlainFolder::new(&[
		("work/.gitignore", "*.env\n"),
		("work/a.txt", "a"),
		("work/b.env", "b"),
		("outside.txt", "outside"),
	]);
	let root = place.path("work");
	let ledger = DraftLedger::new(place.path("draft"));
	let listing = disk_listing(None, &root, &ledger).unwrap();
	let view = disk_view(&root, &listing);

	assert_eq!(text(&view, "a.txt").as_deref(), Some("a"));
	assert_eq!(text(&view, "./x/../a.txt").as_deref(), Some("a"));
	assert_eq!(text(&view, "b.env").as_deref(), Some("b"));
	assert_eq!(text(&view, "../outside.txt").as_deref(), Some("outside"));
	let absolute = place.path("outside.txt");
	assert_eq!(
		text(&view, absolute.to_str().unwrap()).as_deref(),
		Some("outside")
	);
	for absent in ["gone", "a.txt/below", ".", "", "../work"] {
		assert_eq!(text(&view, absent), None, "{absent}");
	}
}

#[test]
fn list_is_read_in_order() {
	let place = PlainFolder::new(&[("a", "1"), ("b", "2")]);
	let listing = place.listing();
	let root = place.root();

	let content_list: Vec<_> = disk_view(&root, &listing)
		.read_list(&["b", "gone", "a"].map(Path::new))
		.into_iter()
		.map(Result::unwrap)
		.collect();

	assert_eq!(
		content_list,
		[Some(b"2".to_vec()), None, Some(b"1".to_vec())]
	);
}

#[test]
fn file_that_changed_after_the_listing_is_an_error_and_never_the_new_text() {
	let place = PlainFolder::new(&[("a", "1")]);
	let listing = place.listing();
	let root = place.root();
	place.write("a", "2");

	let error = disk_view(&root, &listing).read(Path::new("a")).unwrap_err();
	assert!(error.to_string().contains('a'), "{error}");
}

#[test]
fn link_is_followed_through_folders_and_a_loop_is_nothing() {
	let place = PlainFolder::new(&[("shared/a.toml", "a")]);
	place.link("dx", "shared");
	place.link("b.toml", "dx/a.toml");
	place.link("loop", "loop");
	let listing = place.listing();
	let root = place.root();
	let view = disk_view(&root, &listing);
	let followed = |path: &str| read_followed(&view, Path::new(path)).unwrap();

	assert_eq!(followed("b.toml"), Some(b"a".to_vec()));
	assert_eq!(followed("dx/a.toml"), Some(b"a".to_vec()));
	assert_eq!(followed("loop"), None);
	assert_eq!(text(&view, "b.toml").as_deref(), Some("dx/a.toml"));
}
