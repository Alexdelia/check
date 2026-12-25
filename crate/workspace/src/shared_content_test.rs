use std::path::Path;

use crate::shared_content::SharedContent;
use crate::test_support::{PlainFolder, disk_view};

#[test]
fn content_is_read_once_for_every_view_that_names_it() {
	let place = PlainFolder::new(&[("a", "same"), ("b", "same"), ("c", "first"), ("d", "d")]);
	let root = place.root();
	let before = place.listing();
	let shared = SharedContent::default();
	let read = |listing, name_list: &[&str]| -> Vec<Option<String>> {
		let path_list: Vec<&Path> = name_list.iter().map(Path::new).collect();
		shared
			.read_list(&disk_view(&root, listing), &path_list)
			.into_iter()
			.map(|content| {
				content
					.unwrap()
					.map(|text| String::from_utf8(text).unwrap())
			})
			.collect()
	};
	let text = |content: &str| Some(content.to_owned());

	assert_eq!(
		read(&before, &["a", "b", "gone", "c"]),
		[text("same"), text("same"), None, text("first")]
	);
	place.write("c", "second");
	let after = place.listing();
	assert_eq!(
		read(&after, &["c", "a", "d", "b"]),
		[text("second"), text("same"), text("d"), text("same")]
	);
	assert_eq!(read(&before, &["c"]), [text("first")]);
}

#[test]
fn content_that_no_longer_fits_the_listing_is_an_error() {
	let place = PlainFolder::new(&[("a", "one"), ("b", "two")]);
	let listing = place.listing();
	let root = place.root();
	place.write("a", "edited");

	let read_list = SharedContent::default().read_list(
		&disk_view(&root, &listing),
		&[Path::new("a"), Path::new("b")],
	);

	assert_eq!(
		read_list.iter().map(Result::is_ok).collect::<Vec<_>>(),
		[false, true]
	);
}
