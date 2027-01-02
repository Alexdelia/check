use crate::violation::Violation;

const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";

pub(crate) fn judge(content: &[u8]) -> Vec<Violation> {
	if content.starts_with(BYTE_ORDER_MARK) {
		vec![Violation::on_line(1, "byte order mark at the start")]
	} else {
		Vec::new()
	}
}

pub(crate) fn split_mark(content: &[u8]) -> (&[u8], &[u8]) {
	content
		.strip_prefix(BYTE_ORDER_MARK)
		.map_or((&[], content), |rest| (BYTE_ORDER_MARK, rest))
}

pub(crate) fn repair(content: &[u8]) -> Option<Vec<u8>> {
	let mut rest = content.strip_prefix(BYTE_ORDER_MARK)?;
	while let Some(after) = rest.strip_prefix(BYTE_ORDER_MARK) {
		rest = after;
	}
	Some(rest.to_vec())
}
