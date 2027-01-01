use std::path::{Path, PathBuf};

use setting::{ToolCommand, VARIANT_PLACEHOLDER};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CallLine {
	argv: Vec<String>,
	group_list: Vec<(PathBuf, Vec<String>)>,
}

impl CallLine {
	pub(crate) fn argv_in(&self, folder: &Path) -> &[String] {
		self.group_list
			.iter()
			.find(|(directory, _)| directory == folder)
			.map_or(&self.argv, |(_, argv)| argv)
	}

	pub(crate) fn list_of(command: &ToolCommand) -> Vec<Self> {
		let has_place = command
			.argv
			.iter()
			.any(|argument| argument == VARIANT_PLACEHOLDER);
		if command.variant_list.is_empty() || !has_place {
			return vec![Self::of(command, &[])];
		}
		command
			.variant_list
			.iter()
			.map(|variant| Self::of(command, variant))
			.collect()
	}

	fn of(command: &ToolCommand, variant: &[String]) -> Self {
		Self {
			argv: with_variant(&command.argv, variant),
			group_list: command
				.argv_group_list
				.iter()
				.map(|group| (group.directory.clone(), with_variant(&group.argv, variant)))
				.collect(),
		}
	}
}

fn with_variant(argv: &[String], variant: &[String]) -> Vec<String> {
	argv.iter()
		.flat_map(|argument| {
			if argument == VARIANT_PLACEHOLDER {
				variant.to_vec()
			} else {
				vec![argument.clone()]
			}
		})
		.collect()
}
