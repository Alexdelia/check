use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::extent::Extent;
use crate::order::Order;

#[test]
fn order_comes_back_from_its_own_words() {
	let strange = Path::new(OsStr::from_bytes(b"/tmp/\xff \n"));
	for order in [
		Order {
			extent: Extent::Usual,
			folder: strange,
			unit: u64::MAX,
		},
		Order {
			extent: Extent::Marked,
			folder: Path::new("--"),
			unit: 0,
		},
		Order {
			extent: Extent::Divided,
			folder: strange,
			unit: 1,
		},
	] {
		assert_eq!(Order::read(&order.word_list()), Some(order));
	}
}

#[test]
fn other_words_are_no_order() {
	for word_list in [
		"",
		"/run",
		"/run seven",
		"/run 7 more",
		"/run 7 marked divided",
	] {
		let told: Vec<OsString> = word_list.split(' ').map(OsString::from).collect();
		assert_eq!(Order::read(&told), None, "{word_list}");
	}
}
