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
fn index_of_a_repository_is_told() {
	for path in [
		"/work/.git/index",
		"/work/.git/sharedindex.1f",
		"/work/.git/worktrees/a/index",
		"/home/.bare/worktrees/a/index",
	] {
		assert_eq!(
			unseen_list(&opened(path)),
			[Unseen::Repository(PathBuf::from(path))],
			"{path}"
		);
	}
}

#[test]
fn everything_else_of_a_repository_is_an_input_like_any_other() {
	for path in [
		"/work/.git",
		"/work/.git/HEAD",
		"/work/.git/config",
		"/work/.git/info/exclude",
		"/work/.git/refs/heads/index",
		"/work/.github/index",
		"/work/index",
	] {
		assert_eq!(unseen_list(&opened(path)), [], "{path}");
	}
}

#[test]
fn index_the_run_made_is_its_own() {
	let text = concat!(
		"1 mkdir(\"new\", 0777) = 0\n",
		"1 mkdir(\"new/.git\", 0777) = 0\n",
		"1 creat(\"new/.git/index\", 0644) = 3</work/new/.git/index>\n",
		"1 open(\"new/.git/index\", O_RDONLY) = 3</work/new/.git/index>\n",
	);
	assert_eq!(unseen_list(text), []);
}
