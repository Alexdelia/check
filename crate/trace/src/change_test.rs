use std::path::Path;

use crate::Access;
use crate::test_support::{access_list, read, written_list};

#[test]
fn everything_the_run_makes_was_absent_and_is_its_own() {
	for call in [
		r#"mkdir("x", 0777) = 0"#,
		r#"mkdirat(AT_FDCWD</work>, "x", 0777) = 0"#,
		r#"mknodat(AT_FDCWD</work>, "x", S_IFIFO|0666) = 0"#,
		r#"symlink("target", "x") = 0"#,
		r#"symlinkat("target", AT_FDCWD</work>, "x") = 0"#,
		r#"linkat(5</work/#1>(deleted), "", AT_FDCWD</work>, "x", AT_EMPTY_PATH) = 0"#,
		r#"bind(3<socket:[1]>, {sa_family=AF_UNIX, sun_path="x"}, 7) = 0"#,
	] {
		let text = format!("1 {call}\n");
		assert_eq!(written_list(&text), ["/work/x"], "{call}");
		assert_eq!(
			access_list(&text),
			[("/work/x".to_owned(), Access::Absent)],
			"{call}"
		);
		assert!(read(&text).modified_set.is_empty(), "{call}");
	}
}

#[test]
fn file_that_had_to_be_there_to_be_changed_is_a_modified_input() {
	for call in [
		r#"unlink("x") = 0"#,
		r#"unlinkat(AT_FDCWD</work>, "x", 0) = 0"#,
		r#"rmdir("x") = 0"#,
		r#"truncate("x", 0) = 0"#,
		r#"rename("x", "y") = 0"#,
		r#"renameat2(AT_FDCWD</work>, "y", AT_FDCWD</work>, "x", RENAME_EXCHANGE) = 0"#,
		r#"open("x", O_WRONLY) = 3</work/x>"#,
		r#"open("x", O_WRONLY|O_TRUNC) = 3</work/x>"#,
	] {
		let text = format!("1 {call}\n");
		let path = Path::new("/work/x");
		assert!(read(&text).modified_set.contains(path), "{call}");
		let own = format!("1 creat(\"x\", 0644) = 3</work/x>\n{text}");
		assert!(!read(&own).modified_set.contains(path), "{call}");
	}
}

#[test]
fn replaced_file_is_only_written() {
	let trace = read("1 creat(\"a\", 0644) = 3</work/a>\n1 rename(\"a\", \"b\") = 0\n");
	assert!(trace.modified_set.is_empty());
	assert!(trace.created_set.is_empty());
	assert!(trace.access_map.is_empty());
}

#[test]
fn mode_changed_after_a_use_is_a_modified_input() {
	let modified = |text: &str| !read(text).modified_set.is_empty();
	let stat = "1 stat(\"x\", {}) = 0\n";
	for call in [
		"1 chmod(\"x\", 0755) = 0\n",
		"1 fchmod(3</work/x>, 0755) = 0\n",
		"1 fchmodat(AT_FDCWD</work>, \"x\", 0755) = 0\n",
		"1 fchmodat2(AT_FDCWD</work>, \"x\", 0755, 0) = 0\n",
	] {
		assert!(modified(&[stat, call].concat()), "{call}");
		assert!(!modified(&[call, stat].concat()), "{call}");
		assert_eq!(
			access_list(call),
			[("/work/x".to_owned(), Access::Stat)],
			"{call}"
		);
	}
	let missing = "1 chmod(\"x\", 0755) = -1 ENOENT (No such file or directory)\n";
	assert_eq!(
		access_list(missing),
		[("/work/x".to_owned(), Access::Absent)]
	);
}

#[test]
fn renamed_file_is_gone_and_its_target_is_written() {
	let text = "52397 renameat2(AT_FDCWD</work>, \"out.tmp\", 5</work/sub>, \"out.txt\", RENAME_NOREPLACE) = 0\n";
	assert_eq!(written_list(text), ["/work/out.tmp", "/work/sub/out.txt"]);
	assert_eq!(
		access_list(text),
		[("/work/sub/out.txt".to_owned(), Access::Absent)]
	);
}

#[test]
fn hard_link_reads_its_source() {
	let text = "1 link(\"a\", \"b\") = 0\n";
	assert_eq!(
		access_list(text),
		[
			("/work/a".to_owned(), Access::Read),
			("/work/b".to_owned(), Access::Absent),
		]
	);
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
			("/work/draft".to_owned(), Access::Absent),
			("/work/draft/a".to_owned(), Access::Absent),
			("/work/draft/b".to_owned(), Access::Stat),
			("/work/final/a".to_owned(), Access::Absent),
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
			("/work/again".to_owned(), Access::Absent),
			("/work/tmp/../source/a.rs".to_owned(), Access::Stat),
			("/work/tmp/../source/b.rs".to_owned(), Access::Stat),
			("/work/tmp/../source/c.rs".to_owned(), Access::Absent),
			("/work/tmp/draft".to_owned(), Access::Absent),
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
		[
			("/work/link".to_owned(), Access::Absent),
			("/work/link/a".to_owned(), Access::Absent),
		]
	);
}

#[test]
fn own_links_in_a_circle_end() {
	let text = concat!(
		"1 symlink(\"b\", \"a\") = 0\n",
		"1 symlink(\"a\", \"b\") = 0\n",
		"1 stat(\"a/x\", 0x1) = -1 ELOOP (Too many levels of symbolic links)\n",
	);
	assert_eq!(read(text).access_map.len(), 3);
}

#[test]
fn only_a_file_whose_whole_content_is_new_is_replaced() {
	for (call, is_replaced) in [
		(
			r#"open("x", O_WRONLY|O_CREAT|O_TRUNC, 0666) = 3</work/x>"#,
			true,
		),
		(r#"creat("x", 0644) = 3</work/x>"#, true),
		(r#"rename("y", "x") = 0"#, true),
		(r#"open("x", O_WRONLY|O_CREAT, 0666) = 3</work/x>"#, false),
		(r#"open("x", O_RDWR) = 3</work/x>"#, false),
		(r#"truncate("x", 0) = 0"#, false),
	] {
		let trace = read(&format!("1 {call}\n"));
		let path = Path::new("/work/x");

		assert!(trace.written_set.contains(path), "{call}");
		assert_eq!(trace.replaced_set.contains(path), is_replaced, "{call}");
	}
}

#[test]
fn file_is_overwritten_unread_only_when_nothing_needed_its_content() {
	let over = r#"open("x", O_WRONLY|O_CREAT|O_TRUNC, 0666) = 3</work/x>"#;
	let look = r#"stat("x", {st_mode=S_IFREG|0644}) = 0"#;
	let read_it = r#"open("x", O_RDONLY) = 3</work/x>"#;
	for (call_list, expected) in [
		(&[look, over][..], true),
		(&[look, r#"unlink("x") = 0"#, over], true),
		(&[look, r#"rename("y", "x") = 0"#], true),
		(&[over, read_it], true),
		(&[read_it, over], false),
		(&[r#"truncate("x", 0) = 0"#, over], false),
		(&[r#"rename("x", "y") = 0"#, over], false),
		(&[r#"chmod("x", 0600) = 0"#, over], false),
		(&[look], false),
	] {
		let text = format!("1 {text}\n", text = call_list.join("\n1 "));
		let is_overwritten = read(&text).overwritten_set.contains(Path::new("/work/x"));
		assert_eq!(is_overwritten, expected, "{call_list:?}");
	}
}
