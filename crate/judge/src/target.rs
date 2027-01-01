use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::slice::from_ref;

use setting::FileArgument;
use verdict::Subject;

use crate::CommandRequest;
use crate::batch::batch_list;
use crate::call_line::CallLine;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Target {
	Directory(PathBuf),
	FileList(Vec<PathBuf>),
	Probe(PathBuf),
	Project,
}

impl Target {
	pub(crate) fn directory<'path>(&'path self, request: &CommandRequest<'path>) -> &'path Path {
		match self {
			Self::Directory(directory) => directory,
			Self::FileList(file_list) => {
				file_list.first().map_or(&request.check.directory, |file| {
					request.check.folder_of(file)
				})
			}
			Self::Probe(file) => request.check.folder_of(file),
			Self::Project => &request.check.directory,
		}
	}

	pub(crate) fn file_list(&self, request: &CommandRequest<'_>) -> Option<&[PathBuf]> {
		match self {
			Self::FileList(file_list) if takes_file(request) => Some(file_list),
			Self::Probe(file) if takes_file(request) => Some(from_ref(file)),
			Self::Directory(_) | Self::FileList(_) | Self::Probe(_) | Self::Project => None,
		}
	}

	pub(crate) const fn takes_permit(&self) -> bool {
		!matches!(self, Self::Project)
	}
}

pub(crate) fn subject_set(request: &CommandRequest<'_>) -> BTreeSet<Subject> {
	request.subject_list.iter().cloned().collect()
}

pub(crate) fn takes_file(request: &CommandRequest<'_>) -> bool {
	request.command.file_argument != FileArgument::Unused
}

pub(crate) fn target_list(request: &CommandRequest<'_>, line: &CallLine) -> Vec<Target> {
	let mut target_list = Vec::new();
	let mut file_list = Vec::new();
	for subject in subject_set(request) {
		match subject {
			Subject::Directory(directory) => target_list.push(Target::Directory(directory)),
			Subject::File(file) => file_list.push(file),
			Subject::Project => target_list.push(Target::Project),
		}
	}
	target_list.extend(
		batch_list(request, line, file_list)
			.into_iter()
			.map(Target::FileList),
	);
	target_list
}
