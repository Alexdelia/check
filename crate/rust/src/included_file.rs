use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use source::{Code, Inclusion};

use crate::compiled_source::normal;

const MANIFEST: &str = "Cargo.toml";
const RUST_EXTENSION: &str = "rs";
const UNDOCUMENTED_LIST: [&str; 3] = ["benches", "examples", "tests"];

#[derive(Debug, Default)]
pub(crate) struct IncludedFile {
	pub is_hidden: bool,
	pub path_set: BTreeSet<PathBuf>,
}

impl IncludedFile {
	pub(crate) fn of_documentation<'path>(
		root: &Path,
		path_list: impl Iterator<Item = &'path PathBuf>,
	) -> Self {
		let mut found = Self::default();
		let mut waiting_list: Vec<PathBuf> = path_list
			.filter(|path| is_documented(path))
			.map(|path| root.join(path))
			.collect();
		while let Some(source) = waiting_list.pop() {
			let Ok(text) = fs::read_to_string(&source) else {
				continue;
			};
			let code = Code::of(&text);
			found.is_hidden |= code.hides_inclusion();
			for inclusion in code.inclusion_list() {
				let Some(path) = place(&inclusion, &source) else {
					continue;
				};
				let is_new = found.path_set.insert(path.clone());
				if is_new && is_rust(&path) {
					waiting_list.push(path);
				}
			}
		}
		found
	}
}

pub fn included_file_set<'path, PathList>(root: &Path, path_list: PathList) -> BTreeSet<PathBuf>
where
	PathList: Iterator<Item = &'path PathBuf>,
{
	IncludedFile::of_documentation(root, path_list).path_set
}

fn is_documented(path: &Path) -> bool {
	is_rust(path)
		&& !path.components().any(|part| {
			UNDOCUMENTED_LIST
				.iter()
				.any(|name| part.as_os_str() == *name)
		})
}

fn is_rust(path: &Path) -> bool {
	path.extension() == Some(OsStr::new(RUST_EXTENSION))
}

fn place(inclusion: &Inclusion<'_>, source: &Path) -> Option<PathBuf> {
	let path = inclusion.path();
	if !inclusion.is_from_package {
		return Some(normal(&source.parent()?.join(path)));
	}
	let package = source
		.ancestors()
		.skip(1)
		.find(|folder| folder.join(MANIFEST).is_file())?;
	Some(normal(&package.join(path.trim_start_matches('/'))))
}
