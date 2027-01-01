use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use once::KeyEncoder;

use crate::file_hash::file_hash;
use crate::memo::Memo;
use crate::program_search::ProgramSearch;
use crate::python_package::library_text;
use crate::script::Script;
use crate::store_root::root_text;
use crate::toolchain::{Toolchain, is_proxy};

const DOMAIN: &str = "script";
const VERSION: u32 = 1;

#[derive(Clone, Copy)]
pub(crate) struct ProgramIdentity<'identity> {
	pub memo: Memo<'identity>,
	pub search: ProgramSearch<'identity>,
	pub store_folder: &'identity Path,
	pub toolchain: Toolchain<'identity>,
}

impl ProgramIdentity<'_> {
	fn found(&self, path: &Path, seen_set: &mut BTreeSet<PathBuf>) -> io::Result<String> {
		let real = fs::canonicalize(path)?;
		if is_proxy(path, &real) {
			return self.toolchain.text(path, &real);
		}
		if let Some(text) = root_text(path, &real, self.store_folder) {
			return Ok(text);
		}
		let hash = file_hash(self.memo, &real)?;
		match Script::read(path, &real) {
			Some(script) if seen_set.insert(real) => Ok(self.script_text(&hash, &script, seen_set)),
			_ => Ok(hash),
		}
	}

	fn script_text(&self, hash: &str, script: &Script, seen_set: &mut BTreeSet<PathBuf>) -> String {
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		encoder.push_text(hash);
		let package_text = script
			.library
			.as_ref()
			.map(|library| library_text(library, self.memo.now));
		encoder.push_optional_text(package_text.as_deref());
		let launched = script
			.launched
			.as_ref()
			.and_then(|name| self.search.find(name))
			.map(|program| program.path);
		for named in script.named_list.iter().chain(&launched) {
			let text = self
				.found(named, seen_set)
				.unwrap_or_else(|error| error.kind().to_string());
			encoder.push_text(&text);
		}
		encoder.key().to_string()
	}

	pub(crate) fn text(&self, path: &Path) -> io::Result<String> {
		self.found(path, &mut BTreeSet::new()).map_err(|error| {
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
