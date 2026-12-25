use std::path::{Path, PathBuf};

use crate::PresetInput;
use crate::preset::nearest_config::NearestConfig;
use crate::relative_path::resolved;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Anchor {
	ConfigFolder,
	RunFolder,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ExtendRule {
	pub anchor: Anchor,
	pub name_list: &'static [&'static str],
	pub named: fn(&str) -> Vec<String>,
}

impl ExtendRule {
	fn candidate_list(self, input: &PresetInput<'_>, path: &Path, named: &str) -> Vec<PathBuf> {
		let folder = path.parent().unwrap_or_else(|| Path::new(""));
		let folder_list = match self.anchor {
			Anchor::ConfigFolder => vec![folder],
			Anchor::RunFolder => vec![input.directory, Path::new(""), folder],
		};
		folder_list
			.into_iter()
			.map(|directory| {
				resolved(directory, Path::new(named)).unwrap_or_else(|| directory.join(named))
			})
			.filter(|candidate| !candidate.as_os_str().is_empty())
			.collect()
	}

	pub(super) fn path_list(self, input: &PresetInput<'_>) -> Vec<PathBuf> {
		let mut found: Vec<PathBuf> = input.config.map(Path::to_path_buf).into_iter().collect();
		let mut pending: Vec<(PathBuf, String)> = self
			.start_list(input)
			.into_iter()
			.filter_map(|path| (input.read)(&path).map(|text| (path, text)))
			.collect();
		while let Some((path, text)) = pending.pop() {
			for named in (self.named)(&text) {
				for candidate in self.candidate_list(input, &path, &named) {
					if found.contains(&candidate) {
						continue;
					}
					if let Some(extended) = (input.read)(&candidate) {
						found.push(candidate.clone());
						pending.push((candidate, extended));
					}
				}
			}
		}
		found
	}

	fn start_list(self, input: &PresetInput<'_>) -> Vec<PathBuf> {
		if let Some(config) = input.config {
			return vec![config.to_path_buf()];
		}
		let nested = input
			.project
			.path_list()
			.iter()
			.filter(|path| self.name_list.iter().any(|name| path.ends_with(name)))
			.map(|path| path.to_path_buf());
		let mut start_list: Vec<PathBuf> = NearestConfig::list(input, self.name_list)
			.map(|config| config.path)
			.chain(nested)
			.collect();
		start_list.sort_unstable();
		start_list.dedup();
		start_list
	}
}
