use std::path::Path;

use crate::file_name::file_name;
use crate::violation::Violation;

const COUNTED_CHUNK_LEN: usize = 255;
const GENERATED_OR_LEGAL_NAME_LIST: [&[u8]; 3] = [b"Cargo.lock", b"flake.lock", b"LICENSE"];

pub(crate) fn judge(path: &Path, content: &[u8], limit: usize) -> Vec<Violation> {
	if GENERATED_OR_LEGAL_NAME_LIST.contains(&file_name(path)) {
		return Vec::new();
	}
	let count = line_count(content);
	if count <= limit {
		return Vec::new();
	}
	let first_over = u32::try_from(limit.saturating_add(1)).unwrap_or(u32::MAX);
	let message = format!("{count} lines, limit {limit}");
	vec![Violation::on_line(first_over, message)]
}

fn line_count(content: &[u8]) -> usize {
	let unterminated = content.last().is_some_and(|byte| *byte != b'\n');
	let terminated: usize = content
		.chunks(COUNTED_CHUNK_LEN)
		.map(|chunk| {
			chunk
				.iter()
				.map(|byte| u8::from(*byte == b'\n'))
				.fold(0, u8::wrapping_add)
		})
		.map(usize::from)
		.sum();
	terminated.saturating_add(usize::from(unterminated))
}
