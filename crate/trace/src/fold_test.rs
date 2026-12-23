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
fn file_only_looked_at_before_it_is_written_is_not_modified() {
	assert_eq!(access(&[STAT, WRITE]), Some(Access::Stat));
	assert!(!is_modified(&[STAT, WRITE]));
}

#[test]
fn file_looked_for_and_then_created_is_own_output() {
	assert_eq!(access(&[ABSENT, WRITE]), None);
	assert_eq!(access(&[ABSENT, CREATE, READ]), None);
	assert!(!is_modified(&[ABSENT, CREATE]));
	assert_eq!(written_list(&[ABSENT, CREATE].concat()), ["/work/x"]);
	let lock = "1 open(\"x\", O_RDONLY|O_CREAT, 0666) = 3</work/x>\n";
	assert_eq!(access(&[ABSENT, lock]), None);
	assert_eq!(access(&[lock]), Some(Access::Read));
}
