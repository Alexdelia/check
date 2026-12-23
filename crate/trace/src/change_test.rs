use crate::Access;
use crate::test_support::{access_list, read, written_list};

#[test]
fn every_change_is_own_output() {
	for call in [
		r#"mkdir("x", 0777) = 0"#,
		r#"mkdirat(AT_FDCWD</work>, "x", 0777) = 0"#,
		r#"mknodat(AT_FDCWD</work>, "x", S_IFIFO|0666) = 0"#,
		r#"symlink("target", "x") = 0"#,
		r#"symlinkat("target", AT_FDCWD</work>, "x") = 0"#,
		r#"unlink("x") = 0"#,
		r#"unlinkat(AT_FDCWD</work>, "x", 0) = 0"#,
		r#"rmdir("x") = 0"#,
		r#"truncate("x", 0) = 0"#,
		r#"linkat(5</work/#1>(deleted), "", AT_FDCWD</work>, "x", AT_EMPTY_PATH) = 0"#,
		r#"bind(3<socket:[1]>, {sa_family=AF_UNIX, sun_path="x"}, 7) = 0"#,
	] {
		let text = format!("1 {call}\n");
		assert_eq!(written_list(&text), ["/work/x"], "{call}");
		assert_eq!(access_list(&text), [], "{call}");
	}
}

#[test]
fn renamed_file_is_gone_and_its_target_is_written() {
	let text = "52397 renameat2(AT_FDCWD</work>, \"out.tmp\", 5</work/sub>, \"out.txt\", RENAME_NOREPLACE) = 0\n";
	assert_eq!(written_list(text), ["/work/out.tmp", "/work/sub/out.txt"]);
	assert_eq!(access_list(text), []);
}

#[test]
fn hard_link_reads_its_source() {
	let text = "1 link(\"a\", \"b\") = 0\n";
	assert_eq!(access_list(text), [("/work/a".to_owned(), Access::Read)]);
	assert_eq!(written_list(text), ["/work/b"]);
}

#[test]
fn failed_move_tells_what_it_found() {
	let moved = |error: &str| {
		access_list(&format!("1 rename(\"a\", \"b\") = -1 {error} (text)\n"))
			.into_iter()
			.map(|(path, access)| (path.trim_start_matches("/work/").to_owned(), access))
			.collect::<Vec<_>>()
	};
	let both = |access| vec![("a".to_owned(), access), ("b".to_owned(), access)];
	assert_eq!(moved("ENOENT"), both(Access::Absent));
	assert_eq!(moved("EEXIST"), both(Access::Stat));
	assert_eq!(moved("ENOTDIR"), both(Access::Stat));
	assert_eq!(moved("EXDEV"), [("a".to_owned(), Access::Stat)]);
	assert_eq!(moved("EINVAL"), []);
}

#[test]
fn call_that_never_ended_changes_nothing() {
	for call in [
		r#"rename("a", "b") = ?"#,
		r#"mkdir("a", 0777) = ?"#,
		r#"unlink("a") = ?"#,
		r#"symlink("a", "b") = ?"#,
	] {
		let text = format!("1 {call}\n");
		assert_eq!(written_list(&text), Vec::<String>::new(), "{call}");
		assert_eq!(access_list(&text), [], "{call}");
	}
}

#[test]
fn existing_target_is_looked_at() {
	for call in [
		"mkdir(\"x\", 0777)",
		"symlink(\"a\", \"x\")",
		"unlink(\"x\")",
	] {
		let error = if call.starts_with("unlink") {
			"EISDIR"
		} else {
			"EEXIST"
		};
		let text = format!("1 {call} = -1 {error} (text)\n");
		assert_eq!(
			access_list(&text),
			[("/work/x".to_owned(), Access::Stat)],
			"{call}"
		);
	}
}

#[test]
fn child_of_an_own_folder_stays_own_when_the_folder_is_renamed() {
	let text = concat!(
		"1 mkdir(\"draft\", 0777) = 0\n",
		"1 open(\"draft/a\", O_WRONLY|O_CREAT, 0666) = 3</work/draft/a>\n",
		"1 stat(\"draft/b\", {}) = 0\n",
		"1 rename(\"draft\", \"final\") = 0\n",
		"1 open(\"final/a\", O_RDONLY) = 3</work/final/a>\n",
		"1 open(\"final/b\", O_RDONLY) = 3</work/final/b>\n",
	);
	assert_eq!(
		access_list(text),
		[
			("/work/draft/b".to_owned(), Access::Stat),
			("/work/final/b".to_owned(), Access::Read),
		]
	);
}

#[test]
fn path_through_an_own_link_is_the_path_it_leads_to() {
	let text = concat!(
		"1 symlink(\"../source\", \"/work/tmp/draft\") = 0\n",
		"1 rename(\"/work/tmp/draft\", \"/work/tmp/link\") = 0\n",
		"1 symlink(\"/work/tmp/link\", \"/work/again\") = 0\n",
		"1 stat(\"tmp/link/a.rs\", {}) = 0\n",
		"1 stat(\"again/b.rs\", {}) = 0\n",
		"1 stat(\"again/c.rs\", 0x1) = -1 ENOENT (No such file or directory)\n",
		"1 lstat(\"tmp/link\", {}) = 0\n",
	);
	assert_eq!(
		access_list(text),
		[
			("/work/tmp/../source/a.rs".to_owned(), Access::Stat),
			("/work/tmp/../source/b.rs".to_owned(), Access::Stat),
			("/work/tmp/../source/c.rs".to_owned(), Access::Absent),
		]
	);
}

#[test]
fn removed_own_link_leads_nowhere() {
	let text = concat!(
		"1 symlink(\"/source\", \"link\") = 0\n",
		"1 unlink(\"link\") = 0\n",
		"1 stat(\"link/a\", 0x1) = -1 ENOENT (No such file or directory)\n",
	);
	assert_eq!(
		access_list(text),
		[("/work/link/a".to_owned(), Access::Absent)]
	);
}

#[test]
fn own_links_in_a_circle_end() {
	let text = concat!(
		"1 symlink(\"b\", \"a\") = 0\n",
		"1 symlink(\"a\", \"b\") = 0\n",
		"1 stat(\"a/x\", 0x1) = -1 ELOOP (Too many levels of symbolic links)\n",
	);
	assert_eq!(read(text).access_map.len(), 1);
}
