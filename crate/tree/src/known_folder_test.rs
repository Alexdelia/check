use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::symlink;

use crate::test_support::KnownWorktree;

fn worktree() -> KnownWorktree {
	let known = KnownWorktree::new();
	let repository = &known.repository;
	repository.write(".gitignore", "build/\n*.log\n");
	repository.write("source/one.rs", "one");
	repository.write("source/deep/two.rs", "two");
	repository.write("source/deep/deeper/three.rs", "three");
	repository.write("document/text.md", "text");
	repository.write("build/made.o", "made");
	repository.commit("first");
	known.agree("clean");
	known
}

#[test]
fn edited_and_untracked_file_is_listed() {
	let known = worktree();
	let repository = &known.repository;
	repository.write("source/one.rs", "one changed");
	known.agree("tracked file edited");
	repository.run(&["rm", "--quiet", "--cached", "source/one.rs"]);
	known.agree("edited file taken out of the index");
	repository.run(&["add", "source/one.rs"]);
	known.agree("and added again");
	repository.write("source/deep/new.rs", "new");
	known.agree("untracked file in a known folder");
	repository.write("source/deep/new.rs", "new again");
	known.agree("untracked file edited");
	fs::remove_file(repository.path("source/deep/new.rs")).unwrap();
	known.agree("untracked file deleted");
	repository.write("source/deep/new.rs", "back");
	known.agree("untracked file back");
}

#[test]
fn new_folder_is_walked() {
	let known = worktree();
	let repository = &known.repository;
	fs::create_dir_all(repository.path("fresh/inner")).unwrap();
	known.agree("empty new folder");
	repository.write("fresh/inner/x.txt", "x");
	known.agree("file in the new folder");
	repository.write("fresh/inner/noise.log", "x");
	known.agree("ignored file in the new folder");
	fs::rename(repository.path("fresh"), repository.path("other")).unwrap();
	known.agree("new folder renamed");
	fs::remove_dir_all(repository.path("other")).unwrap();
	known.agree("new folder deleted");
}

#[test]
fn tracked_folder_is_moved_replaced_and_deleted() {
	let known = worktree();
	let repository = &known.repository;
	fs::rename(
		repository.path("source/deep"),
		repository.path("source/moved"),
	)
	.unwrap();
	known.agree("tracked folder renamed");
	symlink("moved", repository.path("source/deep")).unwrap();
	known.agree("link in place of the tracked folder");
	fs::remove_file(repository.path("source/deep")).unwrap();
	fs::rename(
		repository.path("source/moved"),
		repository.path("source/deep"),
	)
	.unwrap();
	known.agree("folder put back");
	fs::remove_dir_all(repository.path("source/deep")).unwrap();
	known.agree("tracked folder deleted");
	repository.write("source/deep/stranger.rs", "stranger");
	known.agree("folder made again with another file");
	repository.run(&["checkout", "--quiet", "--", "source/deep"]);
	known.agree("tracked files restored");
}

#[test]
fn file_becomes_folder_and_folder_becomes_file() {
	let known = worktree();
	let repository = &known.repository;
	fs::remove_file(repository.path("document/text.md")).unwrap();
	repository.write("document/text.md/inside", "inside");
	known.agree("file replaced by a folder");
	fs::remove_dir_all(repository.path("document/text.md")).unwrap();
	repository.run(&["checkout", "--quiet", "--", "document/text.md"]);
	known.agree("file restored");
	fs::remove_dir_all(repository.path("source")).unwrap();
	repository.write("source", "a file");
	known.agree("folder replaced by a file");
	fs::remove_file(repository.path("source")).unwrap();
	repository.run(&["checkout", "--quiet", "--", "source"]);
	known.agree("folder restored");
}

#[test]
fn mode_link_and_old_time_are_seen() {
	let known = worktree();
	let repository = &known.repository;
	symlink("one.rs", repository.path("source/link")).unwrap();
	repository.commit("link");
	known.agree("link");
	fs::remove_file(repository.path("source/link")).unwrap();
	symlink("deep/two.rs", repository.path("source/link")).unwrap();
	known.agree("link leads elsewhere");
	repository.set_mode("source/one.rs", 0o755);
	known.agree("execute bit set");
	repository.set_mode("source/one.rs", 0o644);
	known.agree("execute bit removed");
	let before = fs::metadata(repository.path("source/deep/two.rs")).unwrap();
	repository.write("source/deep/two.rs", "TWO");
	fs::File::options()
		.write(true)
		.open(repository.path("source/deep/two.rs"))
		.unwrap()
		.set_modified(before.modified().unwrap())
		.unwrap();
	known.agree("same size, old time put back");
}

#[test]
fn odd_name_and_unreadable_folder() {
	let known = worktree();
	let repository = &known.repository;
	repository.write("source/line\nfeed.rs", "odd");
	repository.write("source/ leading *?[x].rs", "odd");
	known.agree("name with a line end and with pattern signs");
	fs::write(
		repository
			.path("source")
			.join(OsStr::from_bytes(b"\xff\xfe.rs")),
		"odd",
	)
	.unwrap();
	known.agree("name that is no text");
	repository.set_mode("build", 0o000);
	known.agree("ignored folder that cannot be read");
	repository.set_mode("build", 0o755);
	repository.set_mode("source/deep", 0o000);
	let git = repository.git();
	let wanted = git.worktree_tree().unwrap_err().to_string();
	let found = known.error_text(&git);
	repository.set_mode("source/deep", 0o755);
	assert_eq!(found, wanted);
	known.agree("folder can be read again");
}
