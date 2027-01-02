use std::ffi::OsStr;
use std::fmt::{self, Debug, Formatter};
use std::fs::Metadata;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::{Access, Annex, JudgedTree, Role};

#[derive(Clone, Copy)]
pub struct Place<'place> {
	pub annex: Option<&'place Annex>,
	pub content: &'place dyn Fn(&Path, &Metadata) -> io::Result<String>,
	pub fixed: &'place dyn Fn(&Path) -> bool,
	pub judged: Option<JudgedTree<'place>>,
	pub program: &'place dyn Fn(&OsStr) -> Option<PathBuf>,
	pub refuses: &'place dyn Fn(&OsStr) -> bool,
	pub repository: &'place dyn Fn(&Path) -> io::Result<String>,
	pub role: &'place dyn Fn(&Path, Access) -> Role,
	pub root: &'place Path,
	pub target: Option<&'place Path>,
}

impl<'place> Place<'place> {
	pub fn new(
		root: &'place Path,
		role: &'place dyn Fn(&Path, Access) -> Role,
		content: &'place dyn Fn(&Path, &Metadata) -> io::Result<String>,
	) -> Self {
		Self {
			annex: None,
			content,
			fixed: &|_| false,
			judged: None,
			program: &|_| None,
			refuses: &|_| false,
			repository: &|path| Err(unknown_repository(path)),
			role,
			root,
			target: None,
		}
	}
}

impl Debug for Place<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Place")
			.field("root", &self.root)
			.field("target", &self.target)
			.finish_non_exhaustive()
	}
}

fn unknown_repository(path: &Path) -> io::Error {
	io::Error::new(
		ErrorKind::Unsupported,
		format!(
			"{path}: state of the repository is not known",
			path = path.display()
		),
	)
}
