use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use crate::private_folder::{PrivateFolder, temporary_folder};

#[derive(Clone, Debug)]
pub(crate) struct Mirror {
	pub directory: PathBuf,
	pub rewritten_name_list: Vec<String>,
	pub root: PathBuf,
	pub scratch: PathBuf,
}

impl Mirror {
	pub(crate) fn fill(&self) -> Result<PrivateFolder, String> {
		self.filled()
			.map_err(|cause| format!("cannot make a private view of the project: {cause}"))
	}

	fn fill_folder(&self, folder: &Path, view: &Path, below: Option<&OsStr>) -> io::Result<()> {
		let entry_list = match fs::read_dir(folder) {
			Err(cause) if cause.kind() == ErrorKind::PermissionDenied => return Ok(()),
			read => read?,
		};
		for entry in entry_list {
			let source = entry?.path();
			let name = source.file_name();
			let place = view.join(name.unwrap_or_default());
			let is_copied = self.is_rewritten(name) && source.is_file();
			if is_copied {
				fs::write(&place, fs::read(&source)?)?;
			}
			if !is_copied && name != below {
				symlink(source, place)?;
			}
		}
		Ok(())
	}

	fn filled(&self) -> io::Result<PrivateFolder> {
		let temporary = temporary_folder(&self.scratch)?;
		let root = fs::canonicalize(&self.root)?;
		let run_folder: PathBuf = root.join(&self.directory).components().collect();
		let mut below = None;
		for folder in run_folder.ancestors() {
			let view = view_of(temporary.path(), folder);
			fs::create_dir_all(&view)?;
			self.fill_folder(folder, &view, below)?;
			below = folder.file_name();
		}
		Ok(PrivateFolder {
			companion_set: BTreeSet::new(),
			root: view_of(temporary.path(), &root),
			temporary,
		})
	}

	fn is_rewritten(&self, name: Option<&OsStr>) -> bool {
		self.rewritten_name_list
			.iter()
			.any(|rewritten| Some(OsStr::new(rewritten)) == name)
	}
}

fn view_of(top: &Path, folder: &Path) -> PathBuf {
	top.join(folder.strip_prefix("/").unwrap_or(folder))
}
