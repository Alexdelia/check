use std::ffi::OsString;
use std::iter;
use std::path::Path;

use crate::extent::Extent;
use crate::order::Order;
use crate::told::Told;

fn assert_limit_goes_before(extent: Extent) {
	let order = Order {
		extent,
		folder: Path::new("/a b"),
		unit: 3,
	};
	let with_limit: Vec<OsString> = iter::once(OsString::from("1024"))
		.chain(order.word_list())
		.collect();
	for (word_list, file_limit, expected) in [
		(Vec::new(), None, None),
		(order.word_list(), None, Some(order)),
		(with_limit.clone(), Some("1024"), Some(order)),
		(with_limit[..1].to_vec(), Some("1024"), None),
	] {
		let told = Told::read(&word_list);
		assert_eq!(told.file_limit, file_limit.map(AsRef::as_ref));
		assert_eq!(told.order, expected, "{word_list:?}");
	}
}

#[test]
fn limit_of_open_files_goes_before_the_order() {
	assert_limit_goes_before(Extent::Usual);
	assert_limit_goes_before(Extent::Marked);
}
