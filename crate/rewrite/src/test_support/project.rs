use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::TempDir;
use tree::DraftLedger;

use crate::{ApplyPlace, FileChange, Reader};

#[derive(Debug)]
pub(crate) struct Project {
	_folder: TempDir,
	ledger: DraftLedger,
	root: PathBuf,
	scratch: PathBuf,
}

impl Project {
	pub(crate) fn change(&self, path: &str, judged: &str, content: &str) -> FileChange {
		assert!(self.root.join(path).exists());
		FileChange {
			content: content.as_bytes().to_vec(),
			judged: judged.as_bytes().to_vec(),
			path: path.into(),
		}
	}

	pub(crate) fn name_list(&self, folder: &str) -> Vec<PathBuf> {
		let mut name_list: Vec<PathBuf> = fs::read_dir(self.root.join(folder))
			.unwrap()
			.map(|entry| PathBuf::from(entry.unwrap().file_name()))
			.collect();
		name_list.sort();
		name_list
	}

	pub(crate) fn new(file_list: &[(&str, &str)]) -> Self {
		let folder = TempDir::new().unwrap();
		let top = folder.path().canonicalize().unwrap();
		let project = Self {
			_folder: folder,
			ledger: DraftLedger::new(top.join("draft")),
			root: top.join("project"),
			scratch: top.join("scratch"),
		};
		fs::create_dir_all(&project.root).unwrap();
		for (path, content) in file_list {
			project.write(path, content);
		}
		project
	}

	pub(crate) fn place(&self) -> ApplyPlace<'_> {
		ApplyPlace {
			ledger: &self.ledger,
			root: &self.root,
			thread_count: 2,
		}
	}

	pub(crate) fn read(&self, path: impl AsRef<Path>) -> Vec<u8> {
		fs::read(self.root.join(path)).unwrap()
	}

	pub(crate) fn reader(&self) -> Reader {
		let root = self.root.clone();
		Arc::new(move |path| match fs::read(root.join(path)) {
			Ok(content) => Ok(Some(content)),
			Err(cause) if cause.kind() == ErrorKind::NotFound => Ok(None),
			Err(cause) => Err(cause),
		})
	}

	pub(crate) fn root(&self) -> &Path {
		&self.root
	}

	pub(crate) fn scratch(&self) -> &Path {
		&self.scratch
	}

	pub(crate) fn scratch_count(&self) -> usize {
		fs::read_dir(&self.scratch).map_or(0, Iterator::count)
	}

	pub(crate) fn write(&self, path: impl AsRef<Path>, content: impl AsRef<[u8]>) {
		let place = self.root.join(path);
		fs::create_dir_all(place.parent().unwrap()).unwrap();
		fs::write(place, content).unwrap();
	}
}
