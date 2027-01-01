use std::path::{Path, PathBuf};

use crate::site::Ground;
use crate::trouble::{Attempt, OnDisk as _};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct JudgedProgram {
	pub content: String,
	pub path: PathBuf,
}

impl JudgedProgram {
	pub(crate) fn read(path: &Path, root: &Path, ground: &Ground<'_>) -> Attempt<Self> {
		let full = path.canonicalize().at("read", path)?;
		let inner = full.join("bin/check");
		let program = if inner.is_file() { inner } else { full };
		let call = ground
			.place(root.to_path_buf())
			.git_in(root)
			.argument_list(["hash-object", "--no-filters", "--"])
			.argument(&program);
		let ended = ground.runner.must(&call)?;
		Ok(Self {
			content: String::from_utf8_lossy(&ended.output).trim().to_owned(),
			path: program,
		})
	}
}
