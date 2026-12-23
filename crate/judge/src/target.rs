use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use setting::FileArgument;
use verdict::Subject;

use crate::CommandRequest;
use crate::batch::batch_list;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Target {
	Directory(PathBuf),
	FileList(Vec<PathBuf>),
	Project,
}

impl Target {
	pub(crate) fn directory<'path>(&'path self, request: &CommandRequest<'path>) -> &'path Path {
		match self {
			Self::Directory(directory) => directory,
			Self::FileList(_) | Self::Project => &request.check.directory,
		}
	}

	pub(crate) fn file_list(&self, request: &CommandRequest<'_>) -> Option<&[PathBuf]> {
		match self {
			Self::FileList(file_list) if takes_file(request) => Some(file_list),
			Self::Directory(_) | Self::FileList(_) | Self::Project => None,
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

pub(crate) fn target_list(request: &CommandRequest<'_>, argv: &[String]) -> Vec<Target> {
	let mut target_list = Vec::new();
	let mut file_list = Vec::new();
	for subject in subject_set(request) {
		match subject {
			Subject::Directory(directory) => target_list.push(Target::Directory(directory)),
			Subject::File(file) => file_list.push(file),
			Subject::Project => target_list.push(Target::Project),
		}
	}
	if takes_file(request) {
		target_list.extend(
			batch_list(request, argv, file_list)
				.into_iter()
				.map(Target::FileList),
		);
	} else if !file_list.is_empty() {
		target_list.push(Target::FileList(file_list));
	}
	target_list
}
