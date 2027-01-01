use std::ffi::OsString;

use crate::Link;
use crate::pulled_input::{pulled_name_list, whole_unfound_library};

fn link(text: &str) -> Link {
	let argument_list: Vec<OsString> = text.split_whitespace().map(OsString::from).collect();
	Link::new(&argument_list, &|_| false)
}

#[test]
fn name_that_pulls_a_member_is_found_in_every_spelling() {
	for text in [
		"-Wl,-u,value",
		"-uvalue",
		"-Wl,--undefined=value",
		"-Wl,--undefined,value",
		"-Xlinker -require-defined=value",
	] {
		assert_eq!(pulled_name_list(&link(text)), [b"value"], "{text}");
	}
	for text in ["-Wl,-u", "-Wl,--undefined-version", "-lvalue"] {
		assert!(pulled_name_list(&link(text)).is_empty(), "{text}");
	}
}

#[test]
fn library_is_taken_whole_from_the_option_to_its_end() {
	for (text, is_whole) in [
		("-lv -Wl,--whole-archive", false),
		("-Wl,--whole-archive -lv", true),
		("-Wl,--whole-archive,--no-whole-archive -lv", false),
		("-Wl,--whole-archive -Wl,-Bstatic -lv", true),
		("-Wl,--push-state,--whole-archive,--pop-state -lv", false),
		(
			"-Wl,--whole-archive,--push-state,--no-whole-archive,--pop-state -lv",
			true,
		),
	] {
		let link = link(text);
		let expected = is_whole.then_some("-lv".as_ref());

		assert_eq!(whole_unfound_library(&link), expected, "{text}");
	}
}
