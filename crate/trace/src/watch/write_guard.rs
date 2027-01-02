use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::slice;

use crate::action::Action;
use crate::watch::finding::Finding;

const COMPILED_FOLDER: &str = "__pycache__";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WriteGuard {
	free_list: Vec<PathBuf>,
	guarded_list: Vec<PathBuf>,
}

impl WriteGuard {
	pub(crate) fn denied(&self, finding_list: &[Finding]) -> Option<PathBuf> {
		if self.guarded_list.is_empty() {
			return None;
		}
		finding_list
			.iter()
			.flat_map(action_list)
			.filter(|action| action.kind.changes())
			.flat_map(Action::changed_list)
			.map(|path| real_name(Path::new(OsStr::from_bytes(path))))
			.find(|path| self.guards(path))
	}

	fn guards(&self, path: &Path) -> bool {
		depth_of(path, &self.guarded_list) > depth_of(path, &self.free_list)
			&& !path
				.components()
				.any(|part| part.as_os_str() == COMPILED_FOLDER)
	}

	#[must_use]
	pub fn new(guarded_list: &[PathBuf], free_list: &[PathBuf]) -> Self {
		Self {
			free_list: real_list(free_list),
			guarded_list: real_list(guarded_list),
		}
	}
}

fn action_list(finding: &Finding) -> &[Action] {
	if let Finding::Done(action) = finding {
		return slice::from_ref(action);
	}
	if let Finding::Doubt(doubt) = finding {
		return &doubt.done;
	}
	&[]
}

fn depth_of(path: &Path, folder_list: &[PathBuf]) -> Option<usize> {
	folder_list
		.iter()
		.filter(|folder| path.starts_with(folder))
		.map(|folder| folder.components().count())
		.max()
}

fn real_list(path_list: &[PathBuf]) -> Vec<PathBuf> {
	path_list
		.iter()
		.map(|path| path.canonicalize().unwrap_or_else(|_| path.clone()))
		.collect()
}

fn real_name(path: &Path) -> PathBuf {
	let found = path
		.parent()
		.and_then(|folder| folder.canonicalize().ok())
		.zip(path.file_name());
	found.map_or_else(|| path.to_path_buf(), |(folder, name)| folder.join(name))
}
