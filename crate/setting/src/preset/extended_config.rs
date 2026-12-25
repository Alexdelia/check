use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::PresetInput;
use crate::preset::nearest_config::NearestConfig;
use crate::relative_path::resolved;

const CONFIG_FOLDER: &str = ".config";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Anchor {
	Chain,
	Config,
	Run,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ExtendRule {
	pub anchor: Anchor,
	pub name_list: &'static [&'static str],
	pub named: fn(&str) -> Vec<String>,
}

#[derive(Debug)]
struct Chain {
	config: NearestConfig,
	start: PathBuf,
}

impl ExtendRule {
	fn candidate_list(self, input: &PresetInput<'_>, chain: &Chain, named: &str) -> Vec<PathBuf> {
		let folder = folder_of(&chain.config.path);
		let folder_list = match self.anchor {
			Anchor::Chain => {
				let mut near = vec![folder, &chain.start];
				near.extend(folder.parent().filter(|_| is_config_folder(folder)));
				near
			}
			Anchor::Config => vec![folder],
			Anchor::Run => vec![input.directory, Path::new(""), folder],
		};
		folder_list
			.into_iter()
			.map(|directory| {
				resolved(directory, Path::new(named)).unwrap_or_else(|| directory.join(named))
			})
			.filter(|candidate| !candidate.as_os_str().is_empty())
			.collect()
	}

	fn followed(
		self,
		input: &PresetInput<'_>,
		start_list: Vec<NearestConfig>,
	) -> Vec<NearestConfig> {
		let mut found: Vec<NearestConfig> = Vec::new();
		let mut pending: Vec<Chain> = start_list.into_iter().map(Chain::new).collect();
		while let Some(chain) = pending.pop() {
			for named in (self.named)(&chain.config.text) {
				for path in self.candidate_list(input, &chain, &named) {
					if found.iter().any(|known| known.path == path) {
						continue;
					}
					if let Some(config) = NearestConfig::read(input, &path) {
						found.push(config.clone());
						pending.push(Chain {
							config,
							start: chain.start.clone(),
						});
					}
				}
			}
		}
		found
	}

	pub(super) fn path_list(self, input: &PresetInput<'_>) -> Vec<PathBuf> {
		self.path_list_from(input, self.start_list(input))
	}

	pub(super) fn path_list_from(
		self,
		input: &PresetInput<'_>,
		start_list: Vec<NearestConfig>,
	) -> Vec<PathBuf> {
		let followed = self
			.followed(input, start_list)
			.into_iter()
			.map(|config| config.path)
			.filter(|path| input.config != Some(path));
		input
			.config
			.map(Path::to_path_buf)
			.into_iter()
			.chain(followed)
			.collect()
	}

	pub(super) fn start_list(self, input: &PresetInput<'_>) -> Vec<NearestConfig> {
		if let Some(config) = input.config {
			return NearestConfig::read(input, config).into_iter().collect();
		}
		let mut start_list: Vec<NearestConfig> =
			NearestConfig::list(input, self.name_list).collect();
		for path in input.project.path_list() {
			let is_config = self.name_list.iter().any(|name| is_named(path, name));
			if is_config && start_list.iter().all(|known| known.path != **path) {
				start_list.extend(NearestConfig::read(input, path));
			}
		}
		start_list
	}

	pub(super) fn whole_list(self, input: &PresetInput<'_>) -> Vec<NearestConfig> {
		let start_list = self.start_list(input);
		let followed = self.followed(input, start_list.clone());
		[start_list, followed].concat()
	}
}

impl Chain {
	fn new(config: NearestConfig) -> Self {
		Self {
			start: folder_of(&config.path).to_path_buf(),
			config,
		}
	}
}

fn folder_of(path: &Path) -> &Path {
	path.parent().unwrap_or_else(|| Path::new(""))
}

fn is_config_folder(folder: &Path) -> bool {
	folder.file_name() == Some(OsStr::new(CONFIG_FOLDER))
}

pub(super) fn is_named(path: &Path, name: &str) -> bool {
	path.as_os_str().as_bytes().ends_with(name.as_bytes()) && path.ends_with(name)
}
