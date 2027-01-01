use std::path::{Path, PathBuf};

use setting::FILE_PLACEHOLDER;

use crate::CommandRequest;
use crate::file_argument::file_argument;

const BYTE_LIMIT: usize = 1024 * 1024;

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum UnitFile {
	Given(Vec<PathBuf>),
	Nothing,
	TooMany(usize),
	Unasked,
}

impl UnitFile {
	pub(crate) fn of(request: &CommandRequest<'_>, argv: &[String], folder: &Path) -> Self {
		if !argv.iter().any(|argument| argument == FILE_PLACEHOLDER) {
			return Self::Unasked;
		}
		let check = request.check;
		let mut file_list: Vec<PathBuf> = request
			.project_file
			.list()
			.into_iter()
			.filter(|path| check.own_folder_of(path) == Some(folder) && check.file.selects(path))
			.collect();
		file_list.sort_unstable();
		let size: usize = file_list
			.iter()
			.map(|file| file_argument(folder, file).len().saturating_add(1))
			.sum();
		if file_list.is_empty() {
			Self::Nothing
		} else if size > BYTE_LIMIT {
			Self::TooMany(file_list.len())
		} else {
			Self::Given(file_list)
		}
	}
}
