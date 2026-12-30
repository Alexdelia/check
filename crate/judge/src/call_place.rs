use std::path::{Path, PathBuf};
use std::slice::from_ref;

use capture::{LocalFuture, on_thread};
use finding::Finding;
use setting::FileArgument;

use crate::CommandRequest;
use crate::mirror::Mirror;
use crate::private_folder::{CopyRequest, PrivateFolder};
use crate::target::Target;

type Fill = Box<dyn FnOnce() -> Result<PrivateFolder, String> + Send>;

#[derive(Debug)]
pub(crate) struct CallPlace {
	pub folder: PathBuf,
	pub private: Option<PrivateFolder>,
	pub root: PathBuf,
}

impl CallPlace {
	pub(crate) fn discard(self) -> LocalFuture<'static, ()> {
		Box::pin(async move {
			if let Some(private) = self.private {
				drop(on_thread(move || private.discard()).await);
			}
		})
	}

	pub(crate) fn is_companion(&self, finding: &Finding) -> bool {
		self.private.as_ref().is_some_and(|private| {
			finding
				.path
				.as_ref()
				.is_some_and(|path| private.companion_set.contains(path))
		})
	}

	fn new(root: PathBuf, directory: &Path, private: Option<PrivateFolder>) -> Self {
		Self {
			folder: root.join(directory).components().collect(),
			private,
			root,
		}
	}

	pub(crate) fn of<'call>(
		request: &'call CommandRequest<'call>,
		target: &'call Target,
	) -> LocalFuture<'call, Result<Self, String>> {
		Box::pin(async move {
			let directory = target.directory(request);
			let Some(fill) = private_fill(request, target) else {
				return Ok(Self::new(request.root.to_path_buf(), directory, None));
			};
			let private = on_thread(fill)
				.await
				.map_err(|cause| format!("cannot make a private folder: {cause}"))??;
			Ok(Self::new(private.root.clone(), directory, Some(private)))
		})
	}
}

pub(crate) fn copied_list<'target>(
	request: &CommandRequest<'_>,
	target: &'target Target,
) -> Option<&'target [PathBuf]> {
	match target {
		Target::FileList(file_list) if request.command.file_argument == FileArgument::Folder => {
			Some(file_list)
		}
		Target::Probe(file) if request.command.file_argument == FileArgument::Folder => {
			Some(from_ref(file))
		}
		Target::Directory(_) | Target::FileList(_) | Target::Probe(_) | Target::Project => None,
	}
}

fn private_fill(request: &CommandRequest<'_>, target: &Target) -> Option<Fill> {
	let command = request.command;
	let directory = target.directory(request).to_path_buf();
	let root = request.root.to_path_buf();
	let scratch = request.scratch.to_path_buf();
	if let Some(file_list) = copied_list(request, target) {
		let copy = CopyRequest {
			config_name_list: command.config_name_list.clone(),
			config_path_list: command.config_path_list.clone(),
			directory,
			file_list: file_list.to_vec(),
			root,
			scratch,
		};
		return Some(Box::new(move || PrivateFolder::fill(&copy)));
	}
	if command.rewritten_name_list.is_empty() {
		return None;
	}
	let mirror = Mirror {
		directory,
		rewritten_name_list: command.rewritten_name_list.clone(),
		root,
		scratch,
	};
	Some(Box::new(move || mirror.fill()))
}
