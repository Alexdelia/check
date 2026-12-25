use std::path::PathBuf;

use crate::test_support::{Bench, FakeTool, ran};

fn size_list(bench: &Bench) -> Vec<usize> {
	let tool = FakeTool::new(|_| ran(0, ""));
	assert_eq!(
		bench.judge(&tool).passed_list.len(),
		bench.subject_list.len()
	);
	tool.call_list
		.borrow()
		.iter()
		.map(|call| call.argv().len().saturating_sub(1))
		.collect()
}

fn with_file_count(count: usize, permit_count: usize) -> Bench {
	let name_list: Vec<String> = (0..count).map(|number| format!("{number:04}")).collect();
	let reference_list: Vec<&str> = name_list.iter().map(String::as_str).collect();
	let mut bench = Bench::of_file(&["tool"], &reference_list);
	bench.permit_count = permit_count;
	bench
}

#[test]
fn files_spread_over_the_permits() {
	assert_eq!(
		size_list(&with_file_count(100, 8)),
		[13, 13, 13, 13, 13, 13, 13, 9]
	);
}

#[test]
fn few_files_do_not_start_one_process_each() {
	assert_eq!(size_list(&with_file_count(6, 8)), [4, 2]);
}

#[test]
fn file_limit_cuts_smaller_batches() {
	let mut bench = with_file_count(5, 1);
	bench.command.file_limit = Some(2);
	assert_eq!(size_list(&bench), [2, 2, 1]);
}

#[test]
fn long_names_cut_a_batch_at_100_kib() {
	let mut bench = with_file_count(1000, 1);
	let folder = "x".repeat(200);
	bench.subject_list = (0_i32..1000_i32)
		.map(|number| verdict::Subject::File(PathBuf::from(format!("{folder}/{number:04}"))))
		.collect();
	assert_eq!(size_list(&bench), [497, 497, 6]);
}

#[test]
fn argument_that_holds_a_file_starts_one_process_per_file() {
	let mut bench = with_file_count(3, 1);
	bench.command.argv = vec!["tool".to_owned(), "--in={file}".to_owned()];
	let tool = FakeTool::new(|_| ran(0, ""));
	assert!(bench.judge(&tool).passed());
	assert_eq!(
		tool.argv_list(),
		["tool --in=0000", "tool --in=0001", "tool --in=0002"]
	);
}
