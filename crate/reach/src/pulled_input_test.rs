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
		"-Wl,-e,value",
		"-evalue",
		"-Wl,--entry=value",
		"-Wl,-init=value",
		"-Wl,-fini,value",
		"-Wl,--export-dynamic-symbol=value",
		"-Wl,--undefined-glob=value",
	] {
		let link = link(text);
		let [pulled] = pulled_name_list(&link)[..] else {
			panic!("{text}");
		};
		assert!(pulled.fits(b"value"), "{text}");
		assert!(!pulled.fits(b"values"), "{text}");
	}
	for text in ["-Wl,-u", "-Wl,--undefined-version", "-lvalue"] {
		assert!(pulled_name_list(&link(text)).is_empty(), "{text}");
	}
	for text in [
		"-Wl,--undefined-glob=val*",
		"-Wl,--undefined-glob,val[a-z]e",
		"-Wl,--export-dynamic-symbol=*",
	] {
		let link = link(text);
		assert!(pulled_name_list(&link)[0].fits(b"value"), "{text}");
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
