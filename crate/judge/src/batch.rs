use std::collections::BTreeMap;
use std::mem;
use std::path::{Path, PathBuf};

use crate::call_line::CallLine;
use crate::file_argument::file_argument;
use crate::target::takes_file;
use crate::{CommandRequest, argv};

const BYTE_LIMIT: usize = 100 * 1024;
const SMALLEST_SPREAD: usize = 4;

pub(crate) fn batch_list(
	request: &CommandRequest<'_>,
	line: &CallLine,
	file_list: Vec<PathBuf>,
) -> Vec<Vec<PathBuf>> {
	let file_count = file_list.len();
	let mut file_map: BTreeMap<&Path, Vec<PathBuf>> = BTreeMap::new();
	for file in file_list {
		file_map
			.entry(request.check.folder_of(&file))
			.or_default()
			.push(file);
	}
	if !takes_file(request) {
		return file_map.into_values().collect();
	}
	file_map
		.into_iter()
		.flat_map(|(folder, own_list)| {
			let limit = file_limit(request, line.argv_in(folder), file_count);
			divided(folder, limit, own_list)
		})
		.collect()
}

fn divided(folder: &Path, limit: usize, file_list: Vec<PathBuf>) -> Vec<Vec<PathBuf>> {
	let mut batch_list = Vec::new();
	let mut batch = Vec::new();
	let mut byte_count: usize = 0;
	for file in file_list {
		let size = file_argument(folder, &file).len().saturating_add(1);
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
