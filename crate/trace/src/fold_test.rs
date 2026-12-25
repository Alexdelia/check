use std::path::Path;

use crate::Access;
use crate::test_support::{access_list, read, written_list};

const ABSENT: &str = "1 stat(\"x\", 0x1) = -1 ENOENT (No such file or directory)\n";
const CREATE: &str = "1 open(\"x\", O_RDWR|O_CREAT, 0666) = 3</work/x>\n";
const LIST: &str = "1 getdents64(3</work/x>, 0x1 /* 3 entries */, 32768) = 80\n";
const READ: &str = "1 open(\"x\", O_RDONLY) = 3</work/x>\n";
const STAT: &str = "1 stat(\"x\", {}) = 0\n";
const WRITE: &str = "1 open(\"x\", O_WRONLY|O_CREAT|O_TRUNC, 0666) = 3</work/x>\n";

fn access(line_list: &[&str]) -> Option<Access> {
	access_list(&line_list.concat())
		.into_iter()
		.next()
		.map(|entry| entry.1)
}

fn is_modified(line_list: &[&str]) -> bool {
	read(&line_list.concat())
		.modified_set
		.contains(Path::new("/work/x"))
}

#[test]
fn strongest_use_wins_in_any_order() {
	assert_eq!(access(&[STAT, READ, STAT]), Some(Access::Read));
	assert_eq!(access(&[LIST, STAT]), Some(Access::List));
	assert_eq!(access(&[READ, LIST]), Some(Access::List));
	assert_eq!(access(&[ABSENT, STAT]), Some(Access::Stat));
	assert_eq!(access(&[STAT, ABSENT]), Some(Access::Stat));
}

#[test]
fn own_output_is_no_input() {
	assert_eq!(access(&[WRITE, READ, STAT, LIST]), None);
	assert!(!is_modified(&[WRITE, READ, WRITE]));
}

#[test]
fn input_written_later_is_modified() {
	assert_eq!(access(&[READ, WRITE]), Some(Access::Read));
	assert!(is_modified(&[READ, WRITE]));
	assert!(is_modified(&[CREATE]));
	assert_eq!(written_list(&[READ, WRITE].concat()), ["/work/x"]);
}

#[test]
fn file_only_looked_at_before_it_is_written_is_modified() {
	assert_eq!(access(&[STAT, WRITE]), Some(Access::Stat));
	assert!(is_modified(&[STAT, WRITE]));
}

#[test]
fn file_looked_for_and_then_created_is_own_output() {
	assert_eq!(access(&[ABSENT, WRITE]), Some(Access::Absent));
	assert_eq!(access(&[ABSENT, CREATE, READ]), Some(Access::Absent));
	assert!(!is_modified(&[ABSENT, CREATE]));
	assert_eq!(written_list(&[ABSENT, CREATE].concat()), ["/work/x"]);
	let lock = "1 open(\"x\", O_RDONLY|O_CREAT, 0666) = 3</work/x>\n";
	assert_eq!(access(&[ABSENT, lock]), Some(Access::Absent));
	assert_eq!(access(&[lock]), Some(Access::Read));
}

#[test]
fn old_content_that_survives_a_write_is_an_input() {
	for flag in ["O_WRONLY|O_CREAT|O_APPEND", "O_WRONLY|O_CREAT", "O_WRONLY"] {
		let keep = format!("1 open(\"x\", {flag}, 0666) = 3</work/x>\n");
		assert_eq!(access(&[&keep, READ]), Some(Access::Read), "{flag}");
		assert!(is_modified(&[&keep, READ]), "{flag}");
		assert_eq!(access(&[WRITE, &keep, READ]), None, "{flag}");
		assert!(!is_modified(&[WRITE, &keep, READ]), "{flag}");
	}
	let append = "1 open(\"x\", O_WRONLY|O_CREAT|O_APPEND, 0666) = 3</work/x>\n";
	assert_eq!(access(&[ABSENT, append, READ]), Some(Access::Absent));
	assert!(!is_modified(&[ABSENT, append, READ]));
}

#[test]
fn everything_in_a_new_folder_was_absent() {
	let folder = "1 mkdir(\"d\", 0777) = 0\n";
	let append = "1 open(\"d/x\", O_WRONLY|O_CREAT|O_APPEND, 0666) = 3</work/d/x>\n";
	let look = "1 open(\"d/x\", O_RDONLY) = 3</work/d/x>\n";
	let unlink = "1 unlink(\"d/x\") = 0\n";
	let trace = read(&[folder, append, look, unlink].concat());
	assert!(trace.modified_set.is_empty());
	assert_eq!(
		access_list(&[folder, append, look].concat()),
		[
			("/work/d".to_owned(), Access::Absent),
			("/work/d/x".to_owned(), Access::Absent),
		]
	);
}

#[test]
fn lookup_in_a_new_folder_stays_an_input() {
	let text = concat!(
		"1 mkdir(\"d\", 0777) = 0\n",
		"1 stat(\"d/x\", 0x1) = -1 ENOENT (No such file or directory)\n",
	);
	assert_eq!(
		access_list(text),
		[
			("/work/d".to_owned(), Access::Absent),
			("/work/d/x".to_owned(), Access::Absent),
		]
	);
}

#[test]
fn only_what_the_run_made_for_sure_is_created() {
	let list = "1 getdents64(3</work>, 0x1 /* 3 entries */, 32768) = 80\n";
	let is_created = |line_list: &[&str]| {
		read(&line_list.concat())
			.created_set
			.contains(Path::new("/work/x"))
	};
	let exclusive = "1 open(\"x\", O_WRONLY|O_CREAT|O_EXCL, 0666) = 3</work/x>\n";
	let moved = "1 rename(\"/other/y\", \"x\") = 0\n";
	assert!(is_created(&[list, ABSENT, WRITE]));
	assert!(is_created(&[list, exclusive]));
	assert!(is_created(&[WRITE, list]));
	assert!(!is_created(&[list, WRITE]));
	assert!(!is_created(&[list, moved]));
	assert!(!is_created(&[WRITE]));
}
