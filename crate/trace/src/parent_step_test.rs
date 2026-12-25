use std::path::Path;

use crate::Access;
use crate::test_support::{access_list, read};

const ENTER: &str = "1 openat(AT_FDCWD</work/sub>, \"here\", O_RDONLY) = 3</work/sub/here>\n";

#[test]
fn step_up_from_a_real_folder_is_undone() {
	let text = [
		"1 chdir(\"sub\") = 0\n",
		ENTER,
		"1 stat(\"../a\", {}) = 0\n",
		"1 stat(\"../../b\", {}) = 0\n",
		"1 stat(\"../..\", {}) = 0\n",
		"1 stat(\"../unknown/../c\", {}) = 0\n",
	]
	.concat();
	assert_eq!(
		access_list(&text),
		[
			("/".to_owned(), Access::Stat),
			("/b".to_owned(), Access::Stat),
			("/work/a".to_owned(), Access::Stat),
			("/work/sub".to_owned(), Access::Stat),
			("/work/sub/here".to_owned(), Access::Read),
			("/work/unknown/../c".to_owned(), Access::Stat),
		]
	);
}

#[test]
fn file_read_and_replaced_under_2_spellings_is_modified() {
	let text = [
		"1 open(\"conf\", O_RDONLY) = 3</work/conf>\n",
		"1 creat(\"/new\", 0644) = 3</new>\n",
		"1 chdir(\"sub\") = 0\n",
		"1 rename(\"/new\", \"../conf\") = 0\n",
		ENTER,
	]
	.concat();
	let trace = read(&text);
	assert!(trace.modified_set.contains(Path::new("/work/conf")));
}

#[test]
fn folder_looked_for_and_made_under_2_spellings_is_own() {
	let text = [
		"1 stat(\"made\", 0x1) = -1 ENOENT (No such file or directory)\n",
		"1 chdir(\"sub\") = 0\n",
		"1 mkdir(\"../made\", 0777) = 0\n",
		ENTER,
	]
	.concat();
	let trace = read(&text);
	assert!(trace.written_set.contains(Path::new("/work/made")));
	assert!(
		!trace
			.access_map
			.keys()
			.any(|path| path.ends_with("../made"))
	);
}

#[test]
fn step_up_from_a_folder_that_became_a_link_is_kept() {
	let text = concat!(
		"1 openat(AT_FDCWD</work/sub>, \"here\", O_RDONLY) = 3</work/sub/here>\n",
		"1 rename(\"/work/sub\", \"/work/old\") = 0\n",
		"1 symlink(\"/other/place\", \"/work/sub\") = 0\n",
		"1 stat(\"/work/sub/../a\", {}) = 0\n",
	);
	let trace = read(text);
	assert!(
		trace
			.access_map
			.contains_key(Path::new("/other/place/../a"))
	);
}
