use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use crate::StagedFile;
use crate::test_support::{Repository, file};

fn given(path: impl Into<PathBuf>, content: &str) -> StagedFile {
	StagedFile {
		content: content.as_bytes().to_vec(),
		is_executable: false,
		path: path.into(),
	}
}

fn form(repository: &Repository, path: &str, content: &str) -> String {
	let form_list = repository
		.git()
		.checkout_form(None, &[given(path, content)])
		.unwrap();
	String::from_utf8(form_list.concat()).unwrap()
}

#[test]
fn form_is_the_one_of_a_checkout() {
	let repository = Repository::new();
	repository.write(
		".gitattributes",
		"*.txt text eol=crlf\n*.md text=auto\n*.id ident\n",
	);
	repository.write("sub/a.txt", "old\n");
	repository.commit("one");
	let before = repository.answer(&["ls-files", "--stage"]);
	assert_eq!(form(&repository, "sub/a.txt", "a\nb\r\n"), "a\r\nb\r\n");
	assert_eq!(form(&repository, "a.md", "a\r\n"), "a\n");
	assert_eq!(form(&repository, "plain", "a\r\nb\n"), "a\r\nb\n");
	assert!(form(&repository, "a.id", "$Id$\n").starts_with("$Id: "));
	repository.run(&["config", "core.autocrlf", "true"]);
	assert_eq!(form(&repository, "a.md", "a\n"), "a\r\n");
	assert_eq!(repository.answer(&["ls-files", "--stage"]), before);
}

#[test]
fn id_is_the_one_of_the_filtered_content() {
	let repository = Repository::new();
	repository.write(".gitattributes", "*.txt text eol=crlf\n*.up filter=up\n");
	repository.run(&["config", "filter.up.clean", "tr a-z A-Z"]);
	let raw = PathBuf::from(OsStr::from_bytes(b"raw\xff\r.txt"));
	let id_list = repository
		.git()
		.clean_id_list(&[
			given("a.txt", "1\r\n"),
			given("with\nnewline.txt", "2\r\n"),
			given("\"quoted\\n\".txt", "3\r\n"),
			given(raw, "4\r\n"),
			given("a.up", "five\n"),
			given("plain", "6\r\n"),
		])
		.unwrap();
	let expected = ["1\n", "2\n", "3\n", "4\n", "FIVE\n", "6\r\n"].map(|text| file(text).id);
	assert_eq!(id_list, expected);
}

#[test]
fn nothing_asked_is_nothing_answered() {
	let repository = Repository::new();
	let git = repository.git();
	assert_eq!(git.checkout_form(None, &[]).unwrap().len(), 0);
	assert_eq!(git.clean_id_list(&[]).unwrap().len(), 0);
}
