use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use toml::Value;

use crate::project_view::ProjectView;
use crate::{Kind, Listing, Preset, PresetInput, PresetReach, ToolCommand, ToolFormat, preset};

#[derive(Clone, Debug, Default)]
pub(super) struct Request {
	pub argument: Option<Vec<String>>,
	pub config: Option<PathBuf>,
	pub directory: PathBuf,
	pub file_map: BTreeMap<PathBuf, String>,
	pub listed: bool,
	pub option_map: BTreeMap<String, Value>,
	pub unlisted_set: BTreeSet<PathBuf>,
}

impl Request {
	fn apply<T>(&self, judge: impl FnOnce(&PresetInput<'_>) -> T) -> T {
		let read = |path: &Path| Ok(self.file_map.get(path).cloned());
		let read_list = |wanted: &[&Path]| {
			wanted
				.iter()
				.map(|&path| Some(self.file_map.get(path)?.clone().into_bytes()))
				.collect()
		};
		let path_list: Vec<&Path> = self
			.file_map
			.keys()
			.filter(|path| !self.unlisted_set.contains(*path))
			.map(PathBuf::as_path)
			.collect();
		let listing = Listing {
			path_list: &path_list,
			read_list: &read_list,
		};
		judge(&PresetInput {
			argument: self.argument.as_deref(),
			config: self.config.as_deref(),
			directory: &self.directory,
			folder_set: &BTreeSet::new(),
			option_map: &self.option_map,
			project: &ProjectView::new(&read, self.listed.then_some(listing)),
			read: &|path| self.file_map.get(path).cloned(),
			target: None,
		})
	}

	pub(super) fn argument(mut self, argument: &[&str]) -> Self {
		self.argument = Some(argument.iter().map(|&text| text.to_owned()).collect());
		self
	}

	pub(super) fn build(&self, name: &str) -> Result<Kind, String> {
		self.apply(|input| found(name).kind(input))
	}

	pub(super) fn command(&self, name: &str) -> ToolCommand {
		let Kind::Command(command) = self.build(name).unwrap() else {
			panic!("{name} is no command");
		};
		command
	}

	pub(super) fn config(mut self, path: &str) -> Self {
		self.config = Some(PathBuf::from(path));
		self
	}

	pub(super) fn directory(mut self, path: &str) -> Self {
		self.directory = PathBuf::from(path);
		self
	}

	pub(super) fn file(mut self, path: &str, text: &str) -> Self {
		drop(
			self.file_map
				.insert(Path::new(path).to_path_buf(), text.to_owned()),
		);
		self
	}

	pub(super) fn format(&self, name: &str) -> ToolFormat {
		let Kind::Format(format) = self.build(name).unwrap() else {
			panic!("{name} is no format");
		};
		format
	}

	pub(super) fn listed(mut self) -> Self {
		self.listed = true;
		self
	}

	pub(super) fn option(mut self, name: &str, value: impl Into<Value>) -> Self {
		drop(self.option_map.insert(name.to_owned(), value.into()));
		self
	}

	pub(super) fn reach(&self, name: &str) -> PresetReach {
		self.apply(|input| found(name).reach(input))
	}

	pub(super) fn show(&self) -> String {
		self.apply(|input| format!("{input:?}"))
	}

	pub(super) fn unlisted(mut self, path: &str, text: &str) -> Self {
		let _: bool = self.unlisted_set.insert(PathBuf::from(path));
		self.file(path, text)
	}

	pub(super) fn with_required(self, preset: &Preset) -> Self {
		match preset.name {
			"nix-build" => self.option("attribute", vec!["default"]),
			"pattern" => self.option("pattern", "todo"),
			_ => self,
		}
	}
}

pub(super) fn argv(kind: Kind) -> Option<Vec<String>> {
	match kind {
		Kind::Command(command) => Some(command.argv),
		Kind::Format(format) => Some(format.argv),
		Kind::Policy(_) | Kind::Test(_) => None,
	}
}

pub(super) fn found(name: &str) -> &'static Preset {
	preset(name).unwrap_or_else(|| panic!("no preset {name}"))
}
