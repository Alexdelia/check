use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use once::{Key, KeyEncoder};
use tree::Tree;

const DOMAIN: &str = "check-rust-own-input";
const VERSION: u32 = 1;

#[must_use]
pub fn identity_with_input(identity: &Key, tree: &Tree, input: &dyn Fn(&Path) -> bool) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	encoder.push_key(identity);
	for (path, entry) in tree.iter().filter(|(path, _)| input(path)) {
		encoder.push_byte_list(path.as_os_str().as_bytes());
		encoder.push_byte_list(entry.id.as_bytes());
	}
	encoder.key()
}
