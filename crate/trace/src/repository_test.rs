use std::path::PathBuf;

use crate::Unseen;
use crate::test_support::read;

fn unseen_list(text: &str) -> Vec<Unseen> {
	read(text).unseen_list
}

fn opened(path: &str) -> String {
	format!("1 open(\"{path}\", O_RDONLY) = 3<{path}>\n")
}

#[test]
fn state_of_a_repository_is_told() {
	for path in [
		"/work/.git/config",
		"/work/.git/HEAD",
		"/work/.git/index",
		"/work/.git/refs/heads/main",
		"/work/.git/worktrees/a/index",
		"/home/.bare/worktrees/a/HEAD",
	] {
		assert_eq!(
			unseen_list(&opened(path)),
			[Unseen::Repository(PathBuf::from(path))],
			"{path}"
		);
	}
	assert_eq!(
		unseen_list("1 stat(\".git/MERGE_HEAD\", 0x1) = -1 ENOENT (No such file or directory)\n"),
		[Unseen::Repository(PathBuf::from("/work/.git/MERGE_HEAD"))]
	);
}

#[test]
fn place_of_a_repository_is_an_input_like_any_other() {
	for path in [
		"/work/.git",
		"/work/.git/commondir",
		"/work/.git/info/exclude",
		"/work/.github/a",
		"/work/index",
	] {
		assert_eq!(unseen_list(&opened(path)), [], "{path}");
	}
	assert_eq!(
		unseen_list("1 stat(\"HEAD\", 0x1) = -1 ENOENT (No such file or directory)\n"),
		[]
	);
}

#[test]
fn repository_the_run_made_is_its_own() {
	let text = concat!(
		"1 mkdir(\"new\", 0777) = 0\n",
		"1 mkdir(\"new/.git\", 0777) = 0\n",
		"1 creat(\"new/.git/HEAD\", 0644) = 3</work/new/.git/HEAD>\n",
		"1 open(\"new/.git/HEAD\", O_RDONLY) = 3</work/new/.git/HEAD>\n",
	);
	assert_eq!(unseen_list(text), []);
}
