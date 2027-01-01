use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use trace::Access;

const EXECUTE: u32 = 0o111;

#[derive(Clone, Debug, Default)]
pub(crate) struct ProgramPath(Vec<PathBuf>);

impl ProgramPath {
	fn found(&self, name: &OsStr) -> Option<(usize, PathBuf)> {
		self.0
			.iter()
			.map(|folder| folder.join(name))
			.enumerate()
			.find(|(_, path)| is_program(path))
	}

	pub(crate) fn moved(&self, from: &Path, to: &Path) -> Self {
		Self(
			self.0
				.iter()
				.map(|folder| {
					folder
						.strip_prefix(from)
						.map_or_else(|_| folder.clone(), |rest| to.join(rest))
				})
				.collect(),
		)
	}

	pub(crate) fn name(&self, path: &Path, access: Access) -> Option<OsString> {
		let folder = path.parent()?;
		let position = self.0.iter().position(|known| known == folder)?;
		let name = path.file_name()?;
		let is_answer = match self.found(name) {
			None => access == Access::Absent,
			Some((at, _)) => at == position || (at > position && access == Access::Absent),
		};
		is_answer.then(|| name.to_owned())
	}

	pub(crate) const fn new(folder_list: Vec<PathBuf>) -> Self {
		Self(folder_list)
	}

	pub(crate) fn path(&self, name: &OsStr) -> Option<PathBuf> {
		self.found(name).map(|(_, path)| path)
	}
}

fn is_program(path: &Path) -> bool {
	fs::metadata(path)
		.is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & EXECUTE != 0)
}
