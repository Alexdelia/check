use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStringExt as _;

use crate::output_search_path::without_output_search_path;

fn kept(flag_text: &str, folder_list: &[&str]) -> Option<String> {
	let output_list: Vec<&OsStr> = folder_list.iter().map(OsStr::new).collect();
	without_output_search_path(OsStr::new(flag_text), &output_list)
		.map(|text| text.to_string_lossy().into_owned())
}

#[test]
fn every_library_folder_of_an_output_goes() {
	assert_eq!(kept("-rpath /my repo/out/lib ", &["/my repo/out"]), None);
	assert_eq!(kept("-rpath /r/out/lib64", &["/r/out"]), None);
	assert_eq!(
		kept(
			"-L/s -rpath /r/dev/lib -rpath /r/out/lib -lz",
			&["/r/out", "/r/dev"]
		)
		.as_deref(),
		Some("-L/s   -lz")
	);
}

#[test]
fn any_other_flag_stays() {
	for flag_text in [
		"-rpath /s/lib",
		"-rpath /r/out/lib/plugin",
		"-rpath /r/out/library",
		"-L/r/out/lib",
		"x-rpath /r/out/lib",
	] {
		assert_eq!(kept(flag_text, &["/r/out"]).as_deref(), Some(flag_text));
	}
	assert_eq!(kept("-rpath /lib", &[""]).as_deref(), Some("-rpath /lib"));
	assert_eq!(kept("", &["/r/out"]), None);
}

#[test]
fn non_utf8_folder_is_no_exception() {
	let output = OsString::from_vec(b"/r\xff/out".to_vec());
	let flag_text = OsString::from_vec(b"-rpath /r\xff/out/lib -lz\xfe".to_vec());
	assert_eq!(
		without_output_search_path(&flag_text, &[&output]),
		Some(OsString::from_vec(b" -lz\xfe".to_vec()))
	);
}
