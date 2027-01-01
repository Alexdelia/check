use std::os::unix::ffi::OsStrExt as _;

use finding::Finding;
use once::{Key, KeyEncoder};

const VERSION: u32 = 1;

#[must_use]
pub fn finding_key(finding: &Finding) -> Key {
	let mut encoder = KeyEncoder::new("finding", VERSION);
	encoder.push_byte_list(
		finding
			.path
			.as_ref()
			.map_or(&[], |path| path.as_os_str().as_bytes()),
	);
	for number in [finding.line, finding.column] {
		encoder.push_optional_text(number.map(|known| known.to_string()).as_deref());
	}
	encoder.push_optional_text(finding.code.as_deref());
	encoder.push_text(&finding.message);
	encoder.key()
}
