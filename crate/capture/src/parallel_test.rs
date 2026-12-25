use std::env;
use std::io::ErrorKind;
use std::panic::catch_unwind;

use crate::{Call, Capture as _, System, both, parallel_map};

const NO_THREAD: &str = "CHECK_CAPTURE_NO_THREAD";
const NO_THREAD_TEST: &str = "parallel_test::work_is_done_by_the_caller_when_no_thread_starts";

#[test]
fn output_keeps_the_order_for_every_size() {
	for count in [0_usize, 1, 3, 1000] {
		let item_list: Vec<usize> = (0..count).collect();
		let expected: Vec<usize> = (1..=count).collect();
		for thread_count in [0, 1, 8] {
			assert_eq!(
				parallel_map(thread_count, &item_list, |item| item + 1_usize),
				expected
			);
		}
	}
}

#[test]
fn panic_of_any_part_reaches_the_caller() {
	let item_list: Vec<usize> = (0..100).collect();
	let outcome = catch_unwind(|| {
		parallel_map(8, &item_list, |item| {
			assert_ne!(*item, 50, "stop");
			*item
		})
	});
	drop(outcome.unwrap_err());
	drop(catch_unwind(|| both(|| panic!("stop"), || ())).unwrap_err());
}

#[test]
fn work_is_done_by_the_caller_when_no_thread_starts() {
	if env::var_os(NO_THREAD).is_none() {
		let captured = System
			.run(
				&Call::new("bash", "/")
					.env(NO_THREAD, "1")
					.argument_list(["-c", "ulimit -u 1; exec \"$@\"", "bash"])
					.argument(env::current_exe().unwrap())
					.argument_list(["--exact", NO_THREAD_TEST]),
			)
			.unwrap();
		assert!(captured.passed(), "{text}", text = captured.text());
		return;
	}
	assert_eq!(both(|| "one", || "two"), ("one", "two"));
	assert_eq!(
		parallel_map(4, &["a", "bb", "ccc"], |item| item.len()),
		[1, 2, 3]
	);
	let refused = System.run(&Call::new("cat", "/").with_stdin("text"));
	assert_eq!(refused.unwrap_err().kind(), ErrorKind::WouldBlock);
}
