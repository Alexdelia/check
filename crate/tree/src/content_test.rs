use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::Path;

use capture::Captured;
use capture::test_support::ScriptedCapture;

use crate::test_support::{IsolatedCapture, Repository, file, steady_answer, tree_of};
use crate::{Content, Entry, EntryKind, Git, ObjectFormat, ObjectId, Tree, plain_tree};

fn read_all(content: &Content<'_>, tree: &Tree) -> Vec<Vec<u8>> {
	let file_list: Vec<(&Path, &Entry)> = tree.iter().collect();
	content
		.read_list(&file_list)
		.into_iter()
		.map(Result::unwrap)
		.collect()
}

fn store_call_count(capture: &IsolatedCapture) -> usize {
	capture
		.call_list()
		.iter()
		.filter(|call| call.argv().iter().any(|argument| *argument == "cat-file"))
		.count()
}

#[test]
fn stored_content_is_read_in_order_with_1_call() {
	let repository = Repository::new();
	for name in ["a", "b", "c", "d"] {
		repository.write(name, &format!("first {name}\n\n"));
	}
	symlink("a", repository.path("e")).unwrap();
	let head = repository.commit_id("one");
	repository.write("b", "second b");
	let capture = repository.fresh_capture();
	let git = Git::discover(&capture, repository.root()).unwrap().unwrap();
	let present = git.worktree_tree().unwrap().tree;
	let committed = git.commit_tree(&head).unwrap();
	let expected = [
		"first a\n\n",
		"first b\n\n",
		"first c\n\n",
		"first d\n\n",
		"a",
	];
	let from_store = Content::new(Some(&git), None);
	assert_eq!(
		read_all(&from_store, &committed),
		expected.map(str::as_bytes)
	);
	assert_eq!(store_call_count(&capture), 1);
	let mixed = Content::new(Some(&git), Some((repository.root(), &present)));
	assert_eq!(read_all(&mixed, &committed), expected.map(str::as_bytes));
	assert_eq!(store_call_count(&capture), 2);
	assert_eq!(read_all(&mixed, &present)[1], b"second b");
	assert_eq!(store_call_count(&capture), 2);
}

#[test]
fn disk_alone_is_enough_without_git() {
	let repository = Repository::new();
	repository.write("file", "1");
	symlink("nowhere", repository.path("link")).unwrap();
	let tree = plain_tree(repository.root()).unwrap();
	let content = Content::new(None, Some((repository.root(), &tree)));
	assert_eq!(read_all(&content, &tree), [b"1".as_slice(), b"nowhere"]);
}

#[test]
fn file_changed_after_the_listing_never_gives_the_wrong_content() {
	let repository = Repository::new();
	repository.write("committed", "1");
	repository.commit("one");
	repository.write("untracked", "1");
	let git = repository.git();
	let tree = git.worktree_tree().unwrap().tree;
	repository.write("committed", "2");
	repository.write("untracked", "2");
	let content = Content::new(Some(&git), Some((repository.root(), &tree)));
	let committed = Path::new("committed");
	assert_eq!(content.read(committed, &file("1")).unwrap(), b"1");
	let untracked = Path::new("untracked");
	let same_content_id = content.read(untracked, &file("1"));
	assert_eq!(same_content_id.unwrap(), b"1");
	let never_stored = content.read(untracked, &file("never stored")).unwrap_err();
	assert_eq!(never_stored.kind(), ErrorKind::NotFound);
	assert!(never_stored.to_string().contains("untracked"));
}

#[test]
fn submodule_is_empty() {
	let submodule = Entry {
		id: file("1").id,
		kind: EntryKind::Submodule,
	};
	let content = Content::new(None, None);
	assert_eq!(content.read(Path::new("module"), &submodule).unwrap(), b"");
	assert!(content.read_list(&[]).is_empty());
}

#[test]
fn missing_object_and_other_kind_leave_the_rest_readable() {
	let repository = Repository::new();
	repository.write("file", "1");
	let head = repository.commit_id("one");
	let git = repository.git();
	let content = Content::new(Some(&git), None);
	let commit = Entry {
		id: head,
		kind: EntryKind::File,
	};
	let gone = file("never stored");
	let path = Path::new("file");
	let mut read = content
		.read_list(&[(path, &gone), (path, &commit), (path, &file("1"))])
		.into_iter();
	assert_eq!(
		read.next().unwrap().unwrap_err().kind(),
		ErrorKind::NotFound
	);
	assert_eq!(
		read.next().unwrap().unwrap_err().kind(),
		ErrorKind::NotFound
	);
	assert_eq!(read.next().unwrap().unwrap(), b"1");
}

#[test]
fn failure_of_git_is_the_error_of_every_file() {
	let capture = steady_answer(
		ScriptedCapture::default(),
		&["--git-dir=/g"],
		&[],
		&["cat-file", "--batch"],
		Captured {
			code: Some(128_i32),
			stderr: b"fatal: broken".to_vec(),
			..Captured::default()
		},
	);
	let git = Git::new(&capture, ObjectFormat::Sha1, "/g".into(), "/g".into(), None);
	let entry = file("1");
	let path = Path::new("file");
	let outcome_list = Content::new(Some(&git), None).read_list(&[(path, &entry), (path, &entry)]);
	assert_eq!(outcome_list.len(), 2);
	for outcome in outcome_list {
		assert!(outcome.unwrap_err().to_string().ends_with("fatal: broken"));
	}
}

#[test]
fn converted_file_is_read_as_its_id_says() {
	let repository = Repository::new();
	repository.write(".gitattributes", "*.txt text eol=crlf\n");
	repository.write("a.txt", "one\r\n");
	repository.commit("one");
	let git = repository.git();
	let tree = git.worktree_tree().unwrap().tree;
	let path = Path::new("a.txt");
	let entry = tree.get(path).unwrap();
	assert_eq!(entry.id, ObjectId::of_blob(ObjectFormat::Sha1, b"one\n"));
	let content = Content::new(Some(&git), Some((repository.root(), &tree)));
	assert_eq!(content.read(path, entry).unwrap(), b"one\n");
	assert_eq!(fs::read(repository.path("a.txt")).unwrap(), b"one\r\n");
	assert_eq!(
		tree,
		tree_of(&[
			(".gitattributes", file("*.txt text eol=crlf\n")),
			("a.txt", file("one\n")),
		])
	);
}

#[test]
fn replaced_object_is_never_read() {
	let repository = Repository::new();
	repository.write("file", "good");
	repository.write("other", "replaced");
	repository.commit("one");
	repository.run(&["replace", "HEAD:file", "HEAD:other"]);
	let git = repository.git();
	let content = Content::new(Some(&git), None);
	assert_eq!(
		content.read(Path::new("file"), &file("good")).unwrap(),
		b"good"
	);
}
