use std::path::Path;

use crate::file_name::has_suffix;
use crate::locator::Locator;
use crate::rust_code::rust_code;
use crate::violation::Violation;
use crate::word::{begins_with_word, ends_with_word, occurrence_list};

const ATTRIBUTE_OPENING: &[u8] = b"#[";
const EXEMPT_ARGUMENT: &[u8] = b"(no_mangle)]";
const KEYWORD: &[u8] = b"unsafe";

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	if !has_suffix(path, ".rs") {
		return Vec::new();
	}
	let code = rust_code(content);
	let mut locator = Locator::new(content);
	occurrence_list(&code, KEYWORD)
		.filter_map(|offset| Some((offset, message(&code, offset)?)))
		.map(|(offset, message)| Violation::at(locator.locate(offset), message))
		.collect()
}

fn message(content: &[u8], offset: usize) -> Option<&'static str> {
	let (before, rest) = content.split_at_checked(offset)?;
	let after = rest.strip_prefix(KEYWORD)?;
	if before.ends_with(ATTRIBUTE_OPENING) {
		return (after.trim_ascii_start().starts_with(b"(") && !after.starts_with(EXEMPT_ARGUMENT))
			.then_some("unsafe attribute");
	}
	(!ends_with_word(before) && !begins_with_word(after)).then_some("unsafe code")
}
