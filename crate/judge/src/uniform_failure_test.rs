use std::collections::BTreeSet;

use capture::StepEnd;
use verdict::JudgeEnd;

use crate::test_support::{Bench, FakeTool, file_list_of, ran};

const TRACE: &str = "/gem/lib.rb:3: unsupported locale\n\tfrom main\n";

fn name_list(count: usize) -> Vec<String> {
	(0..count).map(|number| format!("{number}.sh")).collect()
}

fn judged(
	count: usize,
	file_limit: Option<usize>,
	answer: &dyn Fn(&[String]) -> StepEnd,
) -> (JudgeEnd, usize, usize) {
	let name_list = name_list(count);
	let reference_list: Vec<&str> = name_list.iter().map(String::as_str).collect();
	let mut bench = Bench::of_file(&["tool"], &reference_list);
	bench.command.file_limit = file_limit;
	let tool = FakeTool::new(|call| answer(&file_list_of(call)));
	let judgment = bench.judge(&tool);
	(
		judgment.end,
		judgment.failed_list.len(),
		tool.argv_list().len(),
	)
}

fn message(end: &JudgeEnd) -> &str {
	let JudgeEnd::Broken(breakage) = end else {
		panic!("{end:?}");
	};
	&breakage.message
}

#[test]
fn files_that_fail_alike_when_tried_alone_say_that_the_tool_is_broken() {
	let (end, failed, call_count) = judged(100, None, &|_| ran(2, TRACE));

	assert_eq!(
		message(&end),
		"tool fails the same way for each file tried alone (0.sh, 53.sh, 54.sh, 99.sh): /gem/lib.rb:3: unsupported locale"
	);
	assert_eq!((failed, call_count), (0, 7));
}

#[test]
fn text_that_names_the_file_is_followed_to_the_file() {
	let (end, failed, _) = judged(6, None, &|file_list| {
		let bad_list: Vec<&str> = file_list
			.iter()
			.map(String::as_str)
			.filter(|name| ["0.sh", "5.sh"].contains(name))
			.collect();
		ran(
			i32::from(!bad_list.is_empty()),
			&format!("bad: {names}\n", names = bad_list.join(" ")),
		)
	});

	assert_eq!((end, failed), (JudgeEnd::Judged, 2));
}

#[test]
fn tool_that_passed_a_file_is_not_broken() {
	let (end, failed, _) = judged(6, Some(2), &|file_list| {
		let is_bad = file_list
			.iter()
			.any(|name| ["0.sh", "1.sh", "5.sh"].contains(&name.as_str()));
		ran(i32::from(is_bad), if is_bad { "odd\n" } else { "" })
	});

	assert_eq!((end, failed), (JudgeEnd::Judged, 3));
}

fn judged_with_bad(count: usize, bad_list: &[usize], text: &str) -> (JudgeEnd, usize, usize) {
	let bad_name_list: Vec<String> = bad_list
		.iter()
		.map(|number| format!("{number}.sh"))
		.collect();
	judged(count, None, &|file_list| {
		let is_bad = file_list.iter().any(|name| bad_name_list.contains(name));
		ran(i32::from(is_bad), if is_bad { text } else { "" })
	})
}

#[test]
fn two_bad_files_with_the_same_nameless_text_are_both_found() {
	for count in [2_usize, 3, 4, 5, 16, 100, 200] {
		for bad_list in [[0, 1], [0, count - 1], [count.div_euclid(2), count - 1]] {
			let (end, failed, call_count) = judged_with_bad(count, &bad_list, "a TODO is left\n");

			let expected = BTreeSet::from(bad_list).len();
			assert_eq!(
				(&end, failed),
				(&JudgeEnd::Judged, expected),
				"{count} {bad_list:?}"
			);
			assert!(call_count <= 37, "{count} {bad_list:?} {call_count}");
		}
	}
}

#[test]
fn few_files_that_all_fail_alike_are_each_named() {
	let (end, failed, _) = judged_with_bad(4, &[0, 1, 2, 3], "a TODO is left\n");

	assert_eq!((end, failed), (JudgeEnd::Judged, 4));
}

#[test]
fn many_bad_files_that_fail_alike_are_no_broken_tool() {
	let bad_list: Vec<usize> = (0..90).collect();
	let (end, _, _) = judged_with_bad(100, &bad_list, "a TODO is left\n");

	assert_eq!(
		message(&end),
		"32 runs were not enough to tell which files fail, these do: 0.sh, 53.sh, 54.sh"
	);
}
