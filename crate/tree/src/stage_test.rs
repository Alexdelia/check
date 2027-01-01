use std::ffi::OsStr;
use std::fs::{self, File};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::test_support::{Repository, file};
use crate::{EntryKind, StagedFile};

const SPLIT_MARK: &[u8] = b"link";

fn plain(path: impl Into<PathBuf>, content: &str) -> StagedFile {
	StagedFile {
		content: content.as_bytes().to_vec(),
		is_executable: false,
		path: path.into(),
	}
}

fn set_modified(repository: &Repository, path: &str, millisecond: u64) {
	let moment = SystemTime::UNIX_EPOCH
		.checked_add(Duration::from_millis(millisecond))
		.unwrap();
	File::options()
		.write(true)
		.open(repository.path(path))
		.unwrap()
		.set_modified(moment)
		.unwrap();
}

fn staged_list(repository: &Repository) -> Vec<PathBuf> {
	repository
		.git()
		.index_tree(None)
		.unwrap()
		.iter()
		.map(|located| located.0.to_path_buf())
		.collect()
}

#[test]
fn only_the_literal_paths_are_staged() {
	let repository = Repository::new();
	for name in ["*", "a", "-n", ":(top)b", "b", "with\nnewline", "?"] {
		repository.write(name, "1");
	}
	let raw = Path::new(OsStr::from_bytes(b"raw\xff"));
	fs::write(repository.root().join(raw), "1").unwrap();
	let path_list: [PathBuf; 5] = [
		"*".into(),
		"-n".into(),
		":(top)b".into(),
		raw.to_path_buf(),
		"with\nnewline".into(),
	];
	let file_list = path_list.clone().map(|path| plain(path, "1"));
	repository.git().stage(None, &file_list).unwrap();
	assert_eq!(staged_list(&repository), path_list);
}

#[test]
fn edit_made_after_the_repair_stays_unstaged() {
	let repository = Repository::new();
	repository.write("sub/changed", "1");
	repository.write("other", "1");
	repository.commit("one");
	repository.write("sub/changed", "repaired and edited");
	repository.write("other", "2");
	let git = repository.git();
	git.stage(None, &[plain("sub/changed", "repaired")])
		.unwrap();
	let tree = git.index_tree(None).unwrap();
	assert_eq!(tree.get(Path::new("sub/changed")), Some(&file("repaired")));
	assert_eq!(tree.get(Path::new("other")), Some(&file("1")));
	assert_eq!(
		repository.answer(&["diff", "--name-only"]),
		"other\nsub/changed"
	);
	repository.write("sub/changed", "repaired");
	assert_eq!(repository.answer(&["diff", "--name-only"]), "other");
	assert_eq!(
		fs::read_to_string(repository.path("sub/changed")).unwrap(),
		"repaired"
	);
}

#[test]
fn edit_in_the_second_of_its_entry_is_still_seen_by_git() {
	let repository = Repository::new();
	repository.run(&["config", "core.trustCtime", "false"]);
	repository.write("sub/changed", "1");
	repository.write("other", "1");
	set_modified(&repository, "other", 1_000);
	repository.commit("one");
	repository.write("other", "2");
	set_modified(&repository, "other", 1_200);
	set_modified(&repository, ".git/index", 1_500);
	repository
		.git()
		.stage(None, &[plain("sub/changed", "repaired")])
		.unwrap();

	assert_eq!(
		repository.answer(&["diff", "--name-only"]),
		"other\nsub/changed"
	);
}

#[test]
fn line_end_that_git_keeps_as_it_is_stays() {
	let repository = Repository::new();
	repository.write("a.txt", "1\r\n");
	repository.commit("one");
	repository.write(".gitattributes", "* text=auto\n");
	let git = repository.git();
	git.stage(None, &[plain("a.txt", "2\r\n")]).unwrap();

	assert_eq!(
		git.index_tree(None).unwrap().get(Path::new("a.txt")),
		Some(&file("2\r\n"))
	);
}

#[test]
fn index_keeps_the_form_the_user_chose() {
	let repository = Repository::new();
	repository.write("a", "1");
	repository.commit("one");
	repository.run(&["config", "core.splitIndex", "true"]);
	repository.run(&["update-index", "--split-index"]);
	repository.git().stage(None, &[plain("a", "2")]).unwrap();

	assert_eq!(staged_list(&repository), [Path::new("a")]);
	let index = fs::read(repository.path(".git/index")).unwrap();
	assert!(
		index
			.windows(SPLIT_MARK.len())
			.any(|part| part == SPLIT_MARK)
	);
}

#[test]
fn attribute_and_mode_of_the_file_are_followed() {
	let repository = Repository::new();
	repository.write("sub/.gitattributes", "*.txt text eol=crlf\n");
	repository.write("sub/a.txt", "1\r\n");
	repository.write("run", "1");
	repository.set_mode("run", 0o755);
	repository.commit("one");
	repository.write(".gitattributes", "*.md text eol=crlf\n");
	repository.write("a.md", "1\r\n");
	let run = StagedFile {
		is_executable: true,
		..plain("run", "2")
	};
	let git = repository.git();
	git.stage(
		None,
		&[plain("a.md", "2\r\n"), run, plain("sub/a.txt", "2\r\n")],
	)
	.unwrap();
	let tree = git.index_tree(None).unwrap();
	assert_eq!(tree.get(Path::new("a.md")), Some(&file("2\n")));
	assert_eq!(tree.get(Path::new("sub/a.txt")), Some(&file("2\n")));
	assert_eq!(
		tree.get(Path::new("run")).map(|entry| entry.kind),
		Some(EntryKind::Executable)
	);
	assert_eq!(tree.get(Path::new(".gitattributes")), None);
}

#[test]
fn empty_list_stages_nothing() {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.git().stage(None, &[]).unwrap();
	assert_eq!(staged_list(&repository), Vec::<PathBuf>::new());
}
