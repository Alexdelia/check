use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};

use crate::argv::{ArgvPlace, takes_one_file, variant_argv_list};

fn argv(text: &str) -> Vec<String> {
	text.split(' ').map(str::to_owned).collect()
}

fn line(template: &str, directory: &str, file_list: Option<&[&str]>) -> String {
	let path_list: Option<Vec<PathBuf>> =
		file_list.map(|list| list.iter().map(PathBuf::from).collect());
	ArgvPlace {
		directory: Path::new(directory),
		root: Path::new("/r"),
	}
	.word_list(&argv(template), path_list.as_deref())
	.iter()
	.map(|word| word.text().to_string_lossy().into_owned())
	.collect::<Vec<_>>()
	.join(" ")
}

#[test]
fn files_go_at_the_end_without_a_placeholder() {
	assert_eq!(line("tool --", "", Some(&["a", "b/c"])), "tool -- a b/c");
	assert_eq!(line("tool --", "", None), "tool --");
}

#[test]
fn files_go_at_the_place_of_the_placeholder() {
	assert_eq!(line("tool {file} -x", "", Some(&["a", "b"])), "tool a b -x");
	assert_eq!(line("tool --in={file}", "", Some(&["a"])), "tool --in=a");
}

#[test]
fn file_is_seen_from_the_folder_of_the_check() {
	assert_eq!(
		line("tool {file}", "b", Some(&["b/c", "a", "bc/d"])),
		"tool c ../a ../bc/d"
	);
}

#[test]
fn file_starting_with_a_dash_is_no_option() {
	assert_eq!(line("tool", "", Some(&["-rf"])), "tool ./-rf");
	assert_eq!(line("tool", "b", Some(&["b/-rf"])), "tool ./-rf");
}

#[test]
fn root_is_replaced_everywhere() {
	assert_eq!(
		line("{root}/bin/tool --config={root}/x:{root}", "b", None),
		"/r/bin/tool --config=/r/x:/r"
	);
}

#[test]
fn root_before_a_file_makes_it_absolute_whatever_the_folder() {
	assert_eq!(
		line("tool --name={root}/{file} {root}/x", "b", Some(&["b/c"])),
		"tool --name=/r/b/c /r/x"
	);
}

#[test]
fn file_that_is_the_program_is_started_by_its_whole_path() {
	assert_eq!(
		line("{file} --check", "b", Some(&["b/c"])),
		"/r/b/c --check"
	);
}

#[test]
fn placeholder_in_a_name_is_left_alone() {
	assert_eq!(
		line("tool --in={file}", "", Some(&["{root}"])),
		"tool --in={root}"
	);
}

#[test]
fn name_that_is_not_utf_8_is_kept() {
	let name = OsString::from_vec(b"a\xff.sh".to_vec());
	let word_list = ArgvPlace {
		directory: Path::new(""),
		root: Path::new("/r"),
	}
	.word_list(&argv("tool --in={file}"), Some(&[PathBuf::from(name)]));
	assert_eq!(
		word_list[1].text(),
		OsString::from_vec(b"--in=a\xff.sh".to_vec())
	);
}

#[test]
fn placeholder_inside_of_an_argument_takes_one_file() {
	assert!(takes_one_file(&argv("tool --in={file}")));
	assert!(takes_one_file(&argv("{file}")));
	assert!(!takes_one_file(&argv("tool {file}")));
	assert!(!takes_one_file(&argv("tool")));
}

#[test]
fn variant_fills_its_place() {
	let variant_list = [Vec::new(), argv("--features a")];
	assert_eq!(
		variant_argv_list(&argv("tool {variant} --"), &variant_list),
		[argv("tool --"), argv("tool --features a --")]
	);
	assert_eq!(
		variant_argv_list(&argv("tool {variant}"), &[]),
		[argv("tool")]
	);
	assert_eq!(
		variant_argv_list(&argv("tool"), &variant_list),
		[argv("tool")]
	);
}
