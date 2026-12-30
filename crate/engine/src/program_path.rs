use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use crate::interpreter::LostInterpreter;

const EXECUTE_BIT_SET: u32 = 0o111;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ProgramSearch<'call> {
	pub directory: &'call Path,
	pub name: &'call OsStr,
	pub search_path: Option<&'call OsStr>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ProgramFound {
	Absent,
	NotExecutable(PathBuf),
	Ready,
	WithoutInterpreter(LostInterpreter),
}

impl ProgramSearch<'_> {
	fn candidate_list(&self) -> Vec<PathBuf> {
		let name = Path::new(self.name);
		if name.components().count() > 1 || name.is_absolute() {
			return vec![self.directory.join(name)];
		}
		self.search_path.map_or_else(Vec::new, |search_path| {
			env::split_paths(search_path)
				.map(|folder| self.directory.join(folder).join(name))
				.collect()
		})
	}

	pub(crate) fn found(&self) -> ProgramFound {
		let mut refused = None;
		for path in self.candidate_list() {
			match is_executable(&path) {
				Some(true) => {
					return LostInterpreter::of(&path, self.search_path)
						.map_or(ProgramFound::Ready, ProgramFound::WithoutInterpreter);
				}
				Some(false) => refused = refused.or(Some(path)),
				None => {}
			}
		}
		refused.map_or(ProgramFound::Absent, ProgramFound::NotExecutable)
	}
}

fn is_executable(path: &Path) -> Option<bool> {
	fs::metadata(path)
		.ok()
		.filter(fs::Metadata::is_file)
		.map(|metadata| metadata.permissions().mode() & EXECUTE_BIT_SET != 0)
}
