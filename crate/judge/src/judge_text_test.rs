use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

use verdict::Subject;

use crate::shell_quote::shell_quoted;
use crate::test_support::{Bench, FakeTool, file_list_of, ran, ran_with_error};

#[test]
fn environment_is_given_whole_and_never_shown() {
	let mut bench = Bench::new(&["tool"], vec![Subject::Project]);
	bench.env_list = vec![(OsString::from("TOKEN"), OsString::from("hunter2"))];
	let tool = FakeTool::new(|_| ran(1, "it broke"));
	let judgment = bench.judge(&tool);
	let call = tool.call_list.borrow()[0].clone();
	assert!(!call.inherits_env());
	assert_eq!(call.env_list().len(), 1);
	assert_eq!(call.directory(), bench.root());
	assert!(!format!("{judgment:?}").contains("hunter2"));
}

#[test]
fn long_file_list_is_cut_in_the_text_only() {
	let name_list: Vec<String> = (10_i32..23_i32).map(|number| number.to_string()).collect();
	let reference_list: Vec<&str> = name_list.iter().map(String::as_str).collect();
	let bench = Bench::of_file(&["tool", "a b", "{file}", "end"], &reference_list);
	let tool = FakeTool::new(|_| ran(0, ""));
	let judgment = bench.judge(&tool);
	assert_eq!(
		judgment.text,
		"$ tool 'a b' 10 11 12 13 14 15 16 17 18 19 (+3 files) end"
	);
	assert_eq!(file_list_of(&tool.call_list.borrow()[0]).len(), 15);
}

#[test]
fn text_follows_the_order_of_the_starts() {
	let mut bench = Bench::of_file(&["tool"], &["a", "b", "c"]);
	bench.command.file_limit = Some(1);
	bench.permit_count = 3;
	let judgment = bench.judge(&FakeTool::new(|_| ran(0, "")));
	assert_eq!(judgment.text, "$ tool a\n$ tool b\n$ tool c");
}

#[test]
fn large_text_is_not_repeated_in_every_failure() {
	let bench = Bench::of_file(&["tool"], &["a.sh", "b.sh"]);
	let noise = "nothing to see\n".repeat(2000);
	let output = format!("{noise}a.sh:1: error: one\nb.sh:2: error: two\n");
	let judgment = bench.judge(&FakeTool::new(|_| ran(1, &output)));
	assert_eq!(judgment.failed_list[0].failure.text, "a.sh:1: one");
	assert_eq!(judgment.failed_list[1].failure.text, "b.sh:2: two");
	assert!(judgment.text.contains("nothing to see"));
}

#[test]
fn reason_of_a_broken_end_comes_from_the_error_output() {
	let mut bench = Bench::new(&["tool"], vec![Subject::Project]);
	bench.command.finding_exit_list = vec![1_i32];
	let judgment = bench.judge(&FakeTool::new(|_| {
		ran_with_error(Some(2_i32), "\n  usage: tool\nmore")
	}));
	assert!(
		format!("{end:?}", end = judgment.end).contains("tool ended with exit code 2: usage: tool")
	);
	let silent = bench.judge(&FakeTool::new(|_| ran(2, "only this\n")));
	assert!(format!("{end:?}", end = silent.end).contains("exit code 2: only this"));
}

#[test]
fn word_is_quoted_for_a_shell() {
	let quoted = |bytes: &[u8]| shell_quoted(OsStr::from_bytes(bytes));
	assert_eq!(quoted(b"src/a.rs"), "src/a.rs");
	assert_eq!(quoted(b""), "''");
	assert_eq!(quoted(b"it's $HOME"), r"'it'\''s $HOME'");
	assert_eq!(quoted(b"a\nb\xff'"), r"$'a\x0ab\xff\''");
}
