use std::ffi::OsString;

use crate::launch::launch;

#[test]
fn words_that_are_no_order_are_left_to_somebody_else() {
	for word_list in [["check", "run"], ["check", "launcher"]] {
		assert!(launch(&word_list.map(OsString::from)).is_none());
	}
}
