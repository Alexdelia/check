use std::fs;
use std::ops::Range;

use crate::index_file::{IndexFile, Touch};
use crate::index_stamp::{IndexStamp, IndexTime};
use crate::record::path_of;
use crate::test_support::{KnownWorktree, Repository};
use crate::{ObjectFormat, Tree};

const LONG_NAME_LIST: [usize; 5] = [4094, 4095, 4096, 4097, 70_000];

fn index_content(repository: &Repository) -> Vec<u8> {
	fs::read(repository.path(".git/index")).unwrap()
}

fn parsed(content: &[u8], format: ObjectFormat) -> Option<IndexFile> {
	IndexFile::parse(content, format, IndexTime::default())
}

fn tree_of_index(index: &IndexFile) -> Tree {
	Tree::from_entry_list(
		index
			.file_list()
			.iter()
			.map(|file| (path_of(index.path(file)), file.entry))
			.collect(),
	)
}

#[test]
fn every_version_and_format_is_read_like_git_reads_it() {
	for (name, format) in [
		("sha1", ObjectFormat::Sha1),
		("sha256", ObjectFormat::Sha256),
	] {
		let repository = Repository::with_format(name);
		repository.write("a", "a");
		for length in LONG_NAME_LIST {
			let id = repository.answer(&["hash-object", "-w", "a"]);
			let long = format!("100755,{id},{name}", name = "n".repeat(length));
			repository.run(&["update-index", "--add", "--cacheinfo", &long]);
		}
		for padding in 1..10 {
			repository.write(&format!("b/{name}", name = "p".repeat(padding)), "b");
		}
		repository.run(&["add", "b"]);
		for version in ["2", "3", "4"] {
			repository.run(&["update-index", "--index-version", version]);
			let index = parsed(&index_content(&repository), format).unwrap();
			assert_eq!(
				tree_of_index(&index),
				repository.git().index_tree(None).unwrap(),
				"{name} {version}"
			);
		}
	}
}

#[test]
fn cut_or_foreign_index_is_not_read() {
	let repository = Repository::new();
	repository.write("folder/file", "1");
	repository.write("folder/other", "1");
	repository.run(&["add", "--all"]);
	let whole = index_content(&repository);
	assert!(parsed(&whole, ObjectFormat::Sha1).is_some());
	for end in 0..whole.len() {
		assert!(parsed(&whole[..end], ObjectFormat::Sha1).is_none(), "{end}");
	}
	for (position, value) in [(0, b'X'), (7, 5), (7, 1), (8, 0xff)] {
		let mut foreign = whole.clone();
		foreign[position] = value;
		assert!(parsed(&foreign, ObjectFormat::Sha1).is_none(), "{position}");
	}
}

#[test]
fn extension_git_calls_required_is_not_read() {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.run(&["add", "--all"]);
	let mut content = index_content(&repository);
	let trailer = content.split_off(content.len() - ObjectFormat::Sha1.size());
	for (name, is_read) in [(b"ABCD", true), (b"abcd", false), (b"link", false)] {
		let extended = [content.as_slice(), name, &[0, 0, 0, 2, 1, 1], &trailer].concat();
		assert_eq!(
			parsed(&extended, ObjectFormat::Sha1).is_some(),
			is_read,
			"{name:?}"
		);
	}
}

#[test]
fn file_smudged_by_git_is_decided_once() {
	let known = KnownWorktree::new();
	let repository = &known.repository;
	repository.write(".gitattributes", "*.rs text eol=crlf\n");
	repository.write("one.rs", "one\r\n");
	repository.run(&["add", "--all"]);
	repository.write("two.rs", "two\r\n");
	repository.run(&["add", "--all"]);
	known.agree("added in the moment it was written");
	assert_eq!(known.command_list(|| {}), [""; 0]);
}

#[test]
fn entry_that_may_hide_an_edit_is_left_undecided() {
	const SIZE_OF_THE_FIRST_ENTRY: Range<usize> = 48..52;
	let repository = Repository::new();
	repository.write("a", "a");
	repository.run(&["add", "a"]);
	let metadata = fs::symlink_metadata(repository.path("a")).unwrap();
	let content = index_content(&repository);
	let mut smudged = content.clone();
	smudged[SIZE_OF_THE_FIRST_ENTRY].fill(0);
	let modified = IndexStamp::of(&metadata).modified;
	let later = IndexTime {
		nanosecond: 0,
		second: modified.second.saturating_add(1),
	};
	let end_of_the_second = IndexTime {
		nanosecond: 999_999_999,
		..modified
	};
	for (byte_list, written, wanted) in [
		(&content, later, Touch::Untouched),
		(&content, modified, Touch::Undecided),
		(&content, end_of_the_second, Touch::Undecided),
		(&smudged, later, Touch::Undecided),
	] {
		let index = IndexFile::parse(byte_list, ObjectFormat::Sha1, written).unwrap();
		let file = index.find(b"a").unwrap();
		assert_eq!(file.touch(Some(&metadata)), wanted, "{written:?}");
		assert_eq!(file.touch(None), Touch::Touched);
	}
}
