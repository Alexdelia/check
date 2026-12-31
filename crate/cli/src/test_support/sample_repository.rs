use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::init::{Draft, MissingCheck, RepositoryView, SourceFile, drafted};

const EXECUTABLE: u32 = 0o755;

#[derive(Debug)]
pub(crate) struct SampleRepository {
	pub folder: TempDir,
	pub view: RepositoryView,
}

impl SampleRepository {
	pub(crate) fn drafted(&self) -> (Draft, Vec<MissingCheck>) {
		let source = SourceFile::found(&self.view).expect("the hook file is refused");
		drafted(&self.view, source.as_ref())
	}

	pub(crate) fn new(file_list: &[(&str, &str)], program_list: &[&str]) -> Self {
		let folder = tempfile::tempdir().expect("no temporary folder");
		let root = folder.path().join("root");
		let program_folder = folder.path().join("bin");
		fs::create_dir_all(&program_folder).expect("no program folder");
		for (name, text) in file_list {
			let path = root.join(name);
			fs::create_dir_all(path.parent().expect("no parent")).expect("no folder");
			fs::write(path, text).expect("no file");
		}
		for name in program_list {
			let path = program_folder.join(name);
			fs::write(&path, "").expect("no program");
			fs::set_permissions(path, Permissions::from_mode(EXECUTABLE)).expect("not executable");
		}
		Self {
			view: RepositoryView {
				caller_path: vec![folder.path().join("caller")],
				path_list: file_list
					.iter()
					.map(|(name, _)| PathBuf::from(name))
					.collect(),
				root,
				search_path: vec![program_folder],
			},
			folder,
		}
	}

	pub(crate) fn outside(&self, name: &str) -> PathBuf {
		self.folder.path().join(name)
	}
}
