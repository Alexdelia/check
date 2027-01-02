use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::path::Path;

use crate::Access;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Judged {
	Absent,
	AsFound,
	File { id: String, is_executable: bool },
	Folder(Vec<(OsString, JudgedKind)>),
	Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JudgedKind {
	File,
	Folder,
	Link,
}

#[derive(Clone, Copy)]
pub struct JudgedTree<'place>(pub &'place dyn Fn(&Path, Access) -> Judged);

impl Debug for JudgedTree<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("JudgedTree").finish_non_exhaustive()
	}
}
