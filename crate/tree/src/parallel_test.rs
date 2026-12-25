use std::panic::catch_unwind;

use crate::parallel::map;

#[test]
fn output_keeps_the_order_for_every_size() {
	for count in [0_usize, 1, 16, 17, 1000] {
		let item_list: Vec<usize> = (0..count).collect();
		let expected: Vec<usize> = (1..=count).collect();
		assert_eq!(map(&item_list, |item| item + 1), expected);
	}
}

#[test]
fn panic_of_a_worker_reaches_the_caller() {
	let item_list: Vec<usize> = (0..100).collect();
	let outcome = catch_unwind(|| {
		map(&item_list, |item| {
			assert_ne!(*item, 50, "stop");
			*item
		})
	});
	drop(outcome.unwrap_err());
}
