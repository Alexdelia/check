use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::Finding;

#[test]
fn every_name_comes_back_from_the_store() {
	for name in [
		b"src/caf\xe9.txt".as_slice(),
		b"src/\xff\xfe",
		b"src/plain.txt",
		"src/\u{e9}.txt".as_bytes(),
	] {
		let finding = Finding::error("bad").at(Path::new(OsStr::from_bytes(name)));
		let text = serde_json::to_string(&finding).unwrap();
		assert_eq!(serde_json::from_str::<Finding>(&text).unwrap(), finding);
	}
}

#[test]
fn finding_without_a_path_comes_back() {
	let finding = Finding::error("bad");
	let text = serde_json::to_string(&finding).unwrap();
	assert_eq!(text, r#"{"message":"bad","severity":"error"}"#);
	assert_eq!(serde_json::from_str::<Finding>(&text).unwrap(), finding);
}
