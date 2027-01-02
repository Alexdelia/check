use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::ByteRule::{self, Binary, Encoded, Exact, VersionStore};
use crate::test_support::Repository;
use crate::{EndingRule, ending_rule_map};

const RULE: &str = "*.sig binary\n*.dat -text\n*.big filter=lfs diff=lfs merge=lfs -text\n*.key filter=crypt\n*.lock -diff\n*.wide text working-tree-encoding=UTF-16LE\n*.plain working-tree-encoding=utf-8\n[attr]odd -text\n*.odd odd\n";

fn asked<'name>(name_list: &[&'name str]) -> Vec<&'name Path> {
	name_list.iter().copied().map(Path::new).collect()
}

fn known(entry_list: &[(&str, ByteRule)]) -> BTreeMap<PathBuf, ByteRule> {
	entry_list
		.iter()
		.map(|&(name, rule)| (PathBuf::from(name), rule))
		.collect()
}

#[test]
fn bytes_of_a_file_follow_every_place_an_attribute_is_written_at() {
	let repository = Repository::new();
	repository.write(".gitattributes", RULE);
	repository.write("sub/.gitattributes", "*.txt -text\n*.sig text diff\n");
	repository.write(".git/info/attributes", "secret binary\n");

	let found = repository
		.git()
		.byte_rule_map(
			None,
			&asked(&[
				"a.txt",
				"a b.sig",
				"a.dat",
				"a.big",
				"a.key",
				"CVS/a.dat",
				"sub/.hg/a",
				"a.lock",
				"a.odd",
				"a.plain",
				"a.wide",
				"secret",
				"sub/a.txt",
				"sub/a.sig",
			]),
		)
		.unwrap();

	assert_eq!(
		found,
		known(&[
			("a b.sig", Binary),
			("a.big", Binary),
			("CVS/a.dat", VersionStore),
			("sub/.hg/a", VersionStore),
			("a.dat", Exact),
			("a.odd", Exact),
			("a.wide", Encoded),
			("secret", Binary),
			("sub/a.txt", Exact),
		])
	);
}

#[test]
fn bytes_of_a_judged_tree_follow_the_attributes_of_that_tree() {
	let repository = Repository::new();
	repository.write("sub/a.sig", "a");
	let plain = repository.commit_id("plain");
	repository.write("sub/.gitattributes", RULE);
	let ruled = repository.commit_id("ruled");
	repository.write("sub/.gitattributes", "*.sig -text\n");
	let index = fs::read(repository.path(".git/index")).unwrap();
	let git = repository.git();
	let path_list = asked(&["sub/a.sig"]);
	let rule_map = |commit| {
		let tree = git.commit_tree(commit).unwrap();
		git.byte_rule_map(Some(&tree), &path_list).unwrap()
	};

	assert_eq!(rule_map(&plain), known(&[]));
	assert_eq!(rule_map(&ruled), known(&[("sub/a.sig", Binary)]));
	assert_eq!(
		git.byte_rule_map(None, &path_list).unwrap(),
		known(&[("sub/a.sig", Exact)])
	);
	assert_eq!(fs::read(repository.path(".git/index")).unwrap(), index);
}

#[test]
fn name_of_any_byte_gets_its_answer() {
	let repository = Repository::new();
	repository.write(".gitattributes", "*.sig binary\n");
	let name_list = [
		OsStr::from_bytes(b"caf\xe9.sig"),
		OsStr::from_bytes(b"line\nend.sig"),
		OsStr::from_bytes(b"-dash \"quote\".sig"),
	];
	let path_list: Vec<&Path> = name_list.iter().map(Path::new).collect();

	let found = repository.git().byte_rule_map(None, &path_list).unwrap();

	assert_eq!(found.len(), 3);
	assert!(path_list.iter().all(|path| found.contains_key(*path)));
	assert_eq!(
		repository.git().byte_rule_map(None, &[]).unwrap(),
		known(&[])
	);
}

#[test]
fn repository_with_a_split_index_gets_no_file_from_the_question() {
	let repository = Repository::new();
	repository.write(".gitattributes", RULE);
	repository.write("a.sig", "a");
	repository.run(&["config", "core.splitIndex", "true"]);
	let commit = repository.commit_id("ruled");
	let git = repository.git();
	let tree = git.commit_tree(&commit).unwrap();
	let name_list = || {
		let mut name_list: Vec<_> = fs::read_dir(repository.path(".git"))
			.unwrap()
			.map(|entry| entry.unwrap().file_name())
			.collect();
		name_list.sort_unstable();
		name_list
	};
	let before = name_list();

	let found = git.byte_rule_map(Some(&tree), &asked(&["a.sig"])).unwrap();

	assert_eq!(found, known(&[("a.sig", Binary)]));
	assert_eq!(name_list(), before);
}

#[test]
fn the_line_end_of_a_file_is_the_one_its_attributes_name() {
	let repository = Repository::new();
	repository.write(
		".gitattributes",
		"*.bat eol=crlf\n*.sh text eol=lf\n*.md text=auto\n*.bin eol=crlf -text\n",
	);
	repository.write("sub/.gitattributes", "*.sh eol=crlf\n");
	let name_list = asked(&[
		"a.bat", "a.sh", "a.md", "a.bin", "a", "sub/a.sh", "s p\n.sh",
	]);
	let expected: BTreeMap<PathBuf, EndingRule> = [
		("a.bat", EndingRule::CarriageReturnNewline),
		("a.sh", EndingRule::Newline),
		("s p\n.sh", EndingRule::Newline),
		("sub/a.sh", EndingRule::CarriageReturnNewline),
	]
	.map(|(name, rule)| (PathBuf::from(name), rule))
	.into();
	let git = repository.git();
	assert_eq!(ending_rule_map(&git, None, &name_list).unwrap(), expected);

	repository.run(&["add", "."]);
	let tree = git.worktree_tree().unwrap().tree;
	repository.write(".gitattributes", "");
	repository.write("sub/.gitattributes", "");
	assert_eq!(
		ending_rule_map(&git, Some(&tree), &name_list).unwrap(),
		expected
	);
	assert_eq!(ending_rule_map(&git, None, &name_list).unwrap().len(), 0);
}
