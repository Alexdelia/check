use std::iter;
use std::path::{Path, PathBuf};

use setting::{FILE_PLACEHOLDER, Kind, TestRule, ToolCommand, ToolFormat};

const NIX: &str = "nix";
const NIX_PREFIX: &str = "nix-";
const RUST_PREFIX_LIST: [&str; 3] = ["cargo", "clippy-driver", "rust"];

#[derive(Debug, Default)]
pub(crate) struct Tool<'check> {
	pub argument_list: Vec<&'check str>,
	pub config_name_list: &'check [String],
	pub config_path_list: Vec<&'check Path>,
	pub is_test: bool,
	pub listing: &'check [String],
	pub program_list: Vec<&'check str>,
}

impl<'check> Tool<'check> {
	fn of_command(command: &'check ToolCommand) -> Self {
		let argv_list: Vec<&Vec<String>> = iter::once(&command.argv)
			.chain(command.argv_group_list.iter().map(|group| &group.argv))
			.collect();
		let (program_list, argument_list) = divided(&argv_list, &command.program_list);
		Self {
			argument_list: argument_list
				.into_iter()
				.chain(command.variant_list.iter().flatten().map(String::as_str))
				.collect(),
			config_name_list: &command.config_name_list,
			config_path_list: path_list(&command.config_path_list),
			is_test: false,
			listing: &command.listing,
			program_list,
		}
	}

	fn of_format(format: &'check ToolFormat) -> Self {
		let argv_list: Vec<&Vec<String>> = iter::once(&format.argv)
			.chain(format.argv_group_list.iter().map(|group| &group.argv))
			.chain(&format.list_argv)
			.collect();
		let (program_list, argument_list) = divided(&argv_list, &format.program_list);
		Self {
			argument_list,
			config_name_list: &format.config_name_list,
			config_path_list: path_list(&format.config_path_list),
			is_test: false,
			listing: &format.listing,
			program_list,
		}
	}

	pub(crate) fn of_kind(kind: &'check Kind) -> Option<Self> {
		match kind {
			Kind::Command(command) => Some(Self::of_command(command)),
			Kind::Format(format) => Some(Self::of_format(format)),
			Kind::Policy(_) => None,
			Kind::Test(rule) => Some(Self::of_test(rule)),
		}
	}

	fn of_test(rule: &'check TestRule) -> Self {
		Self {
			argument_list: rule.argument_list.iter().map(String::as_str).collect(),
			config_path_list: rule.config.iter().map(PathBuf::as_path).collect(),
			is_test: true,
			program_list: rule.program_list.iter().map(String::as_str).collect(),
			..Self::default()
		}
	}

	fn starts(&self, chosen: impl Fn(&str) -> bool) -> bool {
		self.program_list
			.iter()
			.filter_map(|program| Path::new(program).file_name()?.to_str())
			.any(chosen)
	}

	pub(crate) fn uses_nix(&self) -> bool {
		self.starts(|name| name == NIX || name.starts_with(NIX_PREFIX))
	}

	pub(crate) fn uses_rust(&self) -> bool {
		self.is_test
			|| self.starts(|name| {
				RUST_PREFIX_LIST
					.iter()
					.any(|prefix| name.starts_with(prefix))
			})
	}
}

fn divided<'check>(
	argv_list: &[&'check Vec<String>],
	declared_list: &'check [String],
) -> (Vec<&'check str>, Vec<&'check str>) {
	let first = argv_list.iter().filter_map(|argv| argv.first());
	let rest = argv_list.iter().flat_map(|argv| argv.iter().skip(1));
	let is_known = |text: &&str| !text.contains(FILE_PLACEHOLDER);
	(
		first
			.chain(declared_list)
			.map(String::as_str)
			.filter(is_known)
			.collect(),
		rest.map(String::as_str).filter(is_known).collect(),
	)
}

fn path_list(list: &[PathBuf]) -> Vec<&Path> {
	list.iter().map(PathBuf::as_path).collect()
}
