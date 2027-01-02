use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use crate::check_value::CheckValue;
use crate::config_name::ConfigName;
use crate::glob_cache::GlobCache;
use crate::path_choice::PathChoice;
use crate::preset::given_config::is_given_config;
use crate::project_view::ProjectView;
use crate::taken_folder::taken_folder_set;
use crate::work_folder::config_folder_set;
use crate::{DirectoryRule, FileRule, PartialExclude, Preset, UnitFolder, UnitRule};

const EVERY_FILE: &str = "**";

#[derive(Clone, Copy)]
pub(crate) struct FolderSource<'text> {
	pub cache: &'text GlobCache,
	pub global_exclude: &'text Arc<PartialExclude>,
	pub preset: Option<&'text Preset>,
	pub project: &'text ProjectView<'text>,
	pub value: &'text CheckValue,
}

impl FolderSource<'_> {
	pub(crate) fn folder_set(self) -> Result<BTreeSet<PathBuf>, String> {
		self.folder_set_with(&self.own_exclude())
	}

	pub(crate) fn folder_set_with(self, exclude: &PathChoice) -> Result<BTreeSet<PathBuf>, String> {
		let unit = self.marked_unit();
		if let Some(directory) = &self.value.directory {
			return Ok(unit.map(|_| directory.clone()).into_iter().collect());
		}
		let Some(unit_folder) = unit else {
			return Ok(self.start_folder_set());
		};
		let rule = unit_folder.rule;
		if rule == DirectoryRule::Outermost && self.gives_config() {
			return Ok(BTreeSet::from([PathBuf::new()]));
		}
		let kept = self.kept(exclude)?;
		let taken_set = taken_folder_set(&kept, &unit_folder, self.project);
		let mut folder_set =
			config_folder_set(&unit_folder.marker_list, rule, self.project, |folder| {
				!taken_set.contains(folder)
			});
		if folder_set.is_empty() && rule == DirectoryRule::Outermost {
			let _: bool = folder_set.insert(PathBuf::new());
		}
		Ok(folder_set)
	}

	fn gives_config(self) -> bool {
		self.preset
			.and_then(|preset| preset.judge.tool())
			.is_some_and(|tool| is_given_config(tool, self.value, self.project))
	}

	pub(crate) fn kept(self, exclude: &PathChoice) -> Result<FileRule, String> {
		let of_preset = self
			.preset
			.map_or(&[][..], |preset| preset.file.exclude)
			.iter()
			.map(|&text| text.to_owned())
			.collect::<Vec<String>>();
		FileRule::layered(
			self.cache,
			&[EVERY_FILE.to_owned()],
			&[&PathChoice::from(of_preset), exclude],
			self.global_exclude,
		)
	}

	fn marked_unit(self) -> Option<UnitFolder> {
		if let Some(marker) = &self.value.marker {
			return Some(UnitFolder {
				marker_list: marked_by(marker),
				rule: DirectoryRule::Nearest,
			});
		}
		match self.preset?.unit_rule() {
			UnitRule::Directory(folder) => Some(folder),
			UnitRule::File | UnitRule::Project => None,
		}
	}

	pub(crate) fn own_exclude(self) -> PathChoice {
		self.value.exclude.clone().unwrap_or_default()
	}

	fn start_folder_set(self) -> BTreeSet<PathBuf> {
		self.preset
			.and_then(|preset| preset.judge.tool())
			.filter(|_| !self.gives_config())
			.map_or_else(BTreeSet::new, |tool| {
				config_folder_set(&tool.config_list, tool.start, self.project, |_| true)
			})
	}
}

pub(crate) fn marked_by(marker: &str) -> Vec<ConfigName> {
	vec![ConfigName {
		path: PathBuf::from(marker),
		table: None,
	}]
}
