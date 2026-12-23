use std::fs;
use std::io;
use std::path::Path;

use crate::file_hash::file_hash;
use crate::memo::Memo;
use crate::store_root::root_text;
use crate::toolchain::{Toolchain, is_proxy};

#[derive(Clone, Copy)]
pub(crate) struct ProgramIdentity<'identity> {
	pub memo: Memo<'identity>,
	pub store_folder: &'identity Path,
	pub toolchain: Toolchain<'identity>,
}

impl ProgramIdentity<'_> {
	fn found(&self, path: &Path) -> io::Result<String> {
		let real = fs::canonicalize(path)?;
		if is_proxy(path, &real) {
			return self.toolchain.text(path);
		}
		root_text(path, &real, self.store_folder)
			.map_or_else(|| file_hash(self.memo, &real), Ok)
	}

	pub(crate) fn text(&self, path: &Path) -> io::Result<String> {
		self.found(path).map_err(|error| {
			io::Error::new(
				error.kind(),
				format!(
					"cannot read the program {path}: {error}",
					path = path.display()
				),
			)
		})
	}
}
