use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::PathBuf;

use crate::Closure;

#[test]
fn names_that_are_no_text_are_told_apart() {
	let key = |byte: u8| {
		let path = PathBuf::from(OsString::from_vec(vec![byte]));
		Closure::new(BTreeMap::from([(path, None)]), &BTreeSet::new()).key
	};
	assert_ne!(key(0xfe), key(0xff));
	assert_eq!(key(0xff), key(0xff));
}
