use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::{ModuleOutline, SourceTree, reached_module};

#[derive(Default)]
pub(crate) struct Sample {
	pub asked_list: RefCell<Vec<PathBuf>>,
	pub file_map: BTreeMap<PathBuf, String>,
	pub ignored_map: BTreeMap<PathBuf, String>,
	pub link: Option<(PathBuf, PathBuf)>,
}

impl SourceTree for Sample {
	fn holds_file(&self, path: &Path) -> bool {
		self.file_map.contains_key(&self.real_path(path))
	}

	fn holds_folder(&self, path: &Path) -> bool {
		let real = self.real_path(path);
		self.file_map
			.keys()
			.any(|file| *file != real && file.starts_with(&real))
	}

	fn holds_ignored_file(&self, path: &Path) -> bool {
		self.ignored_map.contains_key(&self.real_path(path))
	}

	fn outline(&self, path: &Path) -> Option<Rc<ModuleOutline>> {
		self.asked_list.borrow_mut().push(path.to_path_buf());
		self.file_map
			.get(path)
			.or_else(|| self.ignored_map.get(path))
			.map(|text| Rc::new(ModuleOutline::of(text)))
	}

	fn real_path(&self, path: &Path) -> PathBuf {
		let mut real = path.to_path_buf();
		if let Some((link, target)) = &self.link {
			while let Ok(rest) = real.strip_prefix(link) {
				real = if rest.as_os_str().is_empty() {
					target.clone()
				} else {
					target.join(rest)
				};
				if target.starts_with(link) {
					break;
				}
			}
		}
		real
	}
}

pub(crate) fn sample(file_list: &[(&str, &str)]) -> Sample {
	Sample {
		file_map: file_list
			.iter()
			.map(|(path, text)| (PathBuf::from(path), (*text).to_owned()))
			.collect(),
		..Sample::default()
	}
}

pub(crate) fn shown_set(path_set: &BTreeSet<PathBuf>) -> Vec<String> {
	let mut path_list: Vec<String> = path_set
		.iter()
		.map(|path| path.to_str().unwrap().to_owned())
		.collect();
	path_list.sort();
	path_list
}

pub(crate) fn walked(root: &str, tree: &Sample) -> Vec<String> {
	shown_set(&reached_module([Path::new(root)], tree).path_set)
}
