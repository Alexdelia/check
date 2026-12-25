use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use once::Key;

use crate::input_digest::InputSource;
use crate::source_mark::{SourceMark, SourcePlace};
use crate::workspace::Package;

#[derive(Debug, Default)]
pub(crate) struct DocumentReach {
	key_list: Vec<(PathBuf, Key)>,
	mark_map: BTreeMap<PathBuf, SourceMark>,
	stray: SourceMark,
}

impl DocumentReach {
	pub(crate) fn key_list(
		&self,
		package: &Package,
		dependency_list: &[&Package],
	) -> impl Iterator<Item = &Key> {
		let own = self.mark_map.get(&package.directory);
		let mark_list: Vec<&SourceMark> = dependency_list
			.iter()
			.filter_map(|dependency| self.mark_map.get(&dependency.directory))
			.chain([&self.stray])
			.collect();
		self.key_list
			.iter()
			.filter(move |(document, _)| {
				own.is_none_or(|mark| mark.reads(document))
					|| mark_list.iter().any(|mark| mark.hands_out(document))
			})
			.map(|(_, key)| key)
	}

	pub(crate) fn read(source: &InputSource<'_>, key_list: Vec<(PathBuf, Key)>) -> Self {
		if key_list.is_empty() {
			return Self::default();
		}
		let document_list: Vec<PathBuf> = key_list.iter().map(|(path, _)| path.clone()).collect();
		let mut mark_map = BTreeMap::new();
		let mut stray = SourceMark::default();
		for path in source.compiled_set {
			let Ok(content) = fs::read(path) else {
				continue;
			};
			let text = String::from_utf8_lossy(&content);
			let folder = owner(source, path);
			let place = SourcePlace {
				document_list: &document_list,
				package: folder.unwrap_or(source.root),
				source: path,
			};
			folder
				.map_or(&mut stray, |known| {
					mark_map.entry(known.to_path_buf()).or_default()
				})
				.add(&text, &place);
		}
		Self {
			key_list,
			mark_map,
			stray,
		}
	}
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
