use setting::Kind;

use crate::cargo_folder::cargo_folder;
use crate::opened::Opened;

const ALL_FEATURE: &str = "--all-features";
const TARGET: &str = "--target";

pub(crate) struct CargoWord(Vec<String>);

impl CargoWord {
	pub(crate) fn names_feature(&self) -> bool {
		self.0
			.iter()
			.any(|word| word == ALL_FEATURE || word == "-F" || word.starts_with("--features"))
	}

	pub(crate) fn of(opened: &Opened) -> Self {
		Self(
			opened
				.check_list
				.iter()
				.filter(|planned| cargo_folder(&planned.check).is_some())
				.flat_map(|planned| word_list(&planned.check.kind))
				.collect(),
		)
	}

	pub(crate) fn target_list(&self) -> Vec<String> {
		let joined = self
			.0
			.iter()
			.filter_map(|word| word.strip_prefix(TARGET)?.strip_prefix('='));
		let apart = self
			.0
			.iter()
			.zip(self.0.iter().skip(1))
			.filter(|(word, _)| *word == TARGET)
			.map(|(_, target)| target.as_str());
		joined.chain(apart).map(str::to_owned).collect()
	}
}

fn word_list(kind: &Kind) -> Vec<String> {
	match kind {
		Kind::Command(command) => command
			.argv
			.iter()
			.chain(command.variant_list.iter().flatten())
			.cloned()
			.collect(),
		Kind::Test(rule) => rule.argument_list.clone(),
		Kind::Format(_) | Kind::Policy(_) => Vec::new(),
	}
}
