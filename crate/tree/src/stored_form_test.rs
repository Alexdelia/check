use crate::StagedFile;
use crate::test_support::Repository;

fn given(path: &str, content: &[u8]) -> StagedFile {
	StagedFile {
		content: content.to_vec(),
		is_executable: false,
		path: path.into(),
	}
}

#[test]
fn form_is_the_one_git_would_store_and_nothing_is_kept() {
	let repository = Repository::new();
	repository.write(
		".gitattributes",
		"*.wide text working-tree-encoding=UTF-16LE\n*.txt text eol=crlf\n",
	);
	repository.commit("one");
	let before = repository.answer(&["count-objects"]);
	let git = repository.git();
	let file_list = [
		given("sub/a \"b\"\n.wide", b"a\0\n\0"),
		given("a.txt", b"a\r\n"),
		given("raw", b"\xff\r\n"),
	];

	assert_eq!(
		git.stored_form(&file_list).unwrap(),
		[b"a\n".as_slice(), b"a\n", b"\xff\r\n"]
	);
	assert_eq!(repository.answer(&["count-objects"]), before);
	assert_eq!(git.stored_form(&[]).unwrap(), Vec::<Vec<u8>>::new());
	let error = git.stored_form(&[given("odd.wide", b"abc")]).unwrap_err();
	assert!(error.to_string().contains("odd.wide"), "{error}");
}
