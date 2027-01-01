use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use verdict::Subject;

use crate::command_line::program;
use crate::{FormatRequest, Reader};

#[derive(Debug)]
pub(crate) struct JudgedFile {
	pub content: Vec<u8>,
	pub folder: PathBuf,
	pub path: PathBuf,
}

#[derive(Debug)]
struct FolderRule {
	beside: bool,
	in_project: bool,
	root: PathBuf,
}

impl FolderRule {
	fn folder(&self, path: &Path, own: &Path) -> PathBuf {
		let wanted = path.parent().filter(|_| self.beside).unwrap_or(own);
		if self.in_project {
			existing_folder(&self.root, wanted)
		} else {
			wanted.to_path_buf()
		}
	}

	fn new(request: &FormatRequest<'_>) -> Self {
		Self {
			beside: request.format.beside,
			in_project: request.format.stdin,
			root: request.root.to_path_buf(),
		}
	}
}

pub(crate) fn content(reader: &Reader, path: &Path) -> Result<Vec<u8>, String> {
	match reader(path) {
		Ok(Some(content)) => Ok(content),
		Ok(None) => Err(unreadable(path, "it is not in the judged files")),
		Err(cause) => Err(unreadable(path, &cause.to_string())),
	}
}

pub(crate) fn existing_folder(root: &Path, folder: &Path) -> PathBuf {
	folder
		.ancestors()
		.find(|ancestor| root.join(ancestor).is_dir())
		.unwrap_or_else(|| Path::new(""))
		.to_path_buf()
}

pub(crate) fn flat<T>(joined: io::Result<Result<T, String>>) -> Result<T, String> {
	joined.unwrap_or_else(|cause| Err(format!("cannot work on a thread: {cause}")))
}

pub(crate) fn judged_file_list<'run>(
	request: &'run FormatRequest<'run>,
) -> LocalFuture<'run, Result<Vec<Arc<JudgedFile>>, String>> {
	Box::pin(async move {
		let place_list: Vec<(PathBuf, PathBuf)> = path_set(request)?
			.into_iter()
			.map(|path| {
				let folder = request.check.folder_of(&path).to_path_buf();
				(path, folder)
			})
			.collect();
		let reader = Arc::clone(request.reader);
		let rule = FolderRule::new(request);
		flat(
			on_thread(move || {
				place_list
					.into_iter()
					.map(|(path, folder)| {
						Ok(Arc::new(JudgedFile {
							content: content(&reader, &path)?,
							folder: rule.folder(&path, &folder),
							path,
						}))
					})
					.collect()
			})
			.await,
		)
	})
}

fn path_set(request: &FormatRequest<'_>) -> Result<BTreeSet<PathBuf>, String> {
	request
		.subject_list
		.iter()
		.map(|subject| match subject {
			Subject::File(path) => Ok(path.clone()),
			Subject::Directory(_) | Subject::Project => Err(format!(
				"{program} formats files, not {place}",
				place = subject
					.path()
					.map_or_else(|| "a project".into(), Path::to_string_lossy),
				program = program(&request.format.argv),
			)),
		})
		.collect()
}

fn unreadable(path: &Path, cause: &str) -> String {
	format!("cannot read {path}: {cause}", path = path.display())
}
