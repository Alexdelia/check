use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use once::Key;
use tree::EntryKind;

use crate::foreign_variable::ForeignVariable;
use crate::input_digest::InputSource;
use crate::source_mark::SourceMark;
use crate::workspace::Package;

const CARGO_FILE_LIST: [&str; 2] = ["Cargo.lock", "Cargo.toml"];
const RUST_EXTENSION: &str = "rs";

#[derive(Debug, Default)]
pub(crate) struct DocumentReach {
	key_list: Vec<(PathBuf, Key)>,
	mark_map: BTreeMap<PathBuf, SourceMark>,
	stray: SourceMark,
}

impl DocumentReach {
	fn add_code(&mut self, source: &InputSource<'_>, document_list: &[PathBuf]) {
		let variable = ForeignVariable::of(source.request, &[source.root, &source.workspace.root]);
		for path in source.compiled_set {
			let is_document = path
				.strip_prefix(source.root)
				.is_ok_and(|inside| (source.request.document)(inside));
			if is_document {
				continue;
			}
			let mark = owner(source, path).map_or(&mut self.stray, |known| {
				self.mark_map.entry(known.to_path_buf()).or_default()
			});
			match fs::read(path) {
				Ok(content) => {
					mark.add(&String::from_utf8_lossy(&content), &variable, document_list);
				}
				Err(_) => mark.leave(),
			}
		}
	}

	fn add_data(&mut self, source: &InputSource<'_>, document_list: &[PathBuf]) {
		for (path, entry) in source.request.tree.iter() {
			let place = source.root.join(path);
			let Some(mark) = owner(source, &place).and_then(|folder| self.mark_map.get_mut(folder))
			else {
				continue;
			};
			if entry.kind == EntryKind::Symlink {
				let target = fs::canonicalize(&place).unwrap_or_else(|_| place.clone());
				mark.add_link(inside(source.root, &target), document_list);
				continue;
			}
			let is_wanted =
				mark.may_be_led_out_by_data() && is_data(path) && !(source.request.document)(path);
			let content = is_wanted.then(|| fs::read(&place).ok()).flatten();
			if let Some(known) = content {
				mark.add_data(&String::from_utf8_lossy(&known), source.root);
			}
		}
	}

	pub(crate) fn key_list(
		&self,
		package: &Package,
		dependency_list: &[&Package],
	) -> impl Iterator<Item = &Key> {
		let own = self.mark_map.get(&package.directory);
		let is_apart = package.has_outside_target || own.is_none();
		let mark_list: Vec<&SourceMark> = dependency_list
			.iter()
			.filter_map(|dependency| self.mark_map.get(&dependency.directory))
			.chain([&self.stray])
			.chain(own)
			.collect();
		self.key_list
			.iter()
			.filter(move |(document, _)| {
				is_apart || mark_list.iter().any(|mark| mark.reads(document))
			})
			.map(|(_, key)| key)
	}

	pub(crate) fn read(source: &InputSource<'_>, key_list: Vec<(PathBuf, Key)>) -> Self {
		if key_list.is_empty() {
			return Self::default();
		}
		let document_list: Vec<PathBuf> = key_list.iter().map(|(path, _)| path.clone()).collect();
		let mut reach = Self {
			key_list,
			..Self::default()
		};
		reach.add_code(source, &document_list);
		reach.add_data(source, &document_list);
		reach
	}
}

fn inside<'path>(root: &Path, target: &'path Path) -> &'path Path {
	if root.starts_with(target) {
		return Path::new("");
	}
	target.strip_prefix(root).unwrap_or(target)
}

fn is_data(path: &Path) -> bool {
	path.extension() != Some(OsStr::new(RUST_EXTENSION))
		&& !path
			.file_name()
			.is_some_and(|name| CARGO_FILE_LIST.iter().any(|known| name == *known))
}

fn owner<'run>(source: &InputSource<'run>, path: &Path) -> Option<&'run Path> {
	source
		.workspace
		.package_list
		.iter()
		.map(|package| package.directory.as_path())
		.filter(|folder| path.starts_with(folder))
		.max_by_key(|folder| folder.components().count())
}
