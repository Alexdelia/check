use std::ffi::{OsStr, OsString};
use std::iter;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::order::Order;

fn read_back(order: &Order<'_>, command: &[&OsStr]) -> Option<(String, Vec<OsString>)> {
	let argument_list: Vec<OsString> = iter::once(OsString::from("check"))
		.chain(order.word_list())
		.chain(command.iter().map(OsString::from))
		.collect();
	Order::read(&argument_list).map(|(found, call)| {
		(
			format!("{found:?}"),
			call.argv().into_iter().map(OsString::from).collect(),
		)
	})
}

#[test]
fn order_comes_back_from_its_own_words() {
	let strange = OsStr::from_bytes(b"/tmp/\xff \n");
	for order in [
		Order {
			folder: Some(Path::new(strange)),
			takes_terminal: true,
			unit: u64::MAX,
		},
		Order {
			folder: None,
			takes_terminal: false,
			unit: 0,
		},
	] {
		let command = ["cat", "--", ""].map(OsStr::new);
		let command_list = command.map(OsString::from).to_vec();
		assert_eq!(
			read_back(&order, &command),
			Some((format!("{order:?}"), command_list))
		);
	}
}

#[test]
fn other_words_are_no_order() {
	for word_list in [
		"check",
		"check launcher",
		"check launcher /run 7 session",
		"check launcher /run seven session cat",
		"check launcher /run 7 window cat",
		"check run /run 7 session cat",
	] {
		let argument_list: Vec<OsString> = word_list.split(' ').map(OsString::from).collect();
		assert_eq!(Order::read(&argument_list).map(|found| found.0), None);
	}
}
