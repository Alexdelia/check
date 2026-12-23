use std::mem;
use std::path::PathBuf;

use crate::file_argument::file_argument;
use crate::{CommandRequest, argv};

const BYTE_LIMIT: usize = 100 * 1024;
const SMALLEST_SPREAD: usize = 4;

pub(crate) fn batch_list(
	request: &CommandRequest<'_>,
	argv: &[String],
	file_list: Vec<PathBuf>,
) -> Vec<Vec<PathBuf>> {
	let limit = file_limit(request, argv, file_list.len());
	let mut batch_list = Vec::new();
	let mut batch = Vec::new();
	let mut byte_count: usize = 0;
	for file in file_list {
		let size = file_argument(&request.check.directory, &file)
			.len()
			.saturating_add(1);
		let is_full = batch.len() >= limit || byte_count.saturating_add(size) > BYTE_LIMIT;
		if is_full && !batch.is_empty() {
			batch_list.push(mem::take(&mut batch));
			byte_count = 0;
		}
		batch.push(file);
		byte_count = byte_count.saturating_add(size);
	}
	if !batch.is_empty() {
		batch_list.push(batch);
	}
	batch_list
}

fn file_limit(request: &CommandRequest<'_>, argv: &[String], file_count: usize) -> usize {
	if argv::takes_one_file(argv) {
		return 1;
	}
	let spread = file_count
		.div_ceil(request.permit_count.max(1))
		.max(SMALLEST_SPREAD);
	request
		.command
		.file_limit
		.map_or(spread, |limit| limit.clamp(1, spread))
}
