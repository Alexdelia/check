use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use toml::Value;

use crate::{Kind, Preset, PresetInput, ToolCommand, ToolFormat, preset};

#[derive(Clone, Debug, Default)]
pub(super) struct Request {
	pub argument: Option<Vec<String>>,
	pub config: Option<PathBuf>,
	pub directory: PathBuf,
	pub file_map: BTreeMap<PathBuf, String>,
	pub option_map: BTreeMap<String, Value>,
}

impl Request {
	pub(super) fn argument(mut self, argument: &[&str]) -> Self {
		self.argument = Some(argument.iter().map(|&text| text.to_owned()).collect());
		self
	}

	pub(super) fn build(&self, name: &str) -> Result<Kind, String> {
		(found(name).build)(&PresetInput {
			argument: self.argument.as_deref(),
			config: self.config.as_deref(),
			directory: &self.directory,
			option_map: &self.option_map,
			read: &|path| self.file_map.get(path).cloned(),
		})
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

	pub(super) fn option(mut self, name: &str, value: impl Into<Value>) -> Self {
		drop(self.option_map.insert(name.to_owned(), value.into()));
		self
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
