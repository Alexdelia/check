use std::path::{Path, PathBuf};

use plan::{PlannedCheck, ReadyCheck};
use setting::Kind;
use tree::WorktreeListing;

use crate::check_end::Warning;

const NAMED_LIMIT: usize = 5;
const NIX: &str = "nix";
const NIX_PREFIX: &str = "nix-";

fn runs_nix(planned: &PlannedCheck) -> bool {
	let Kind::Command(command) = &planned.check.kind else {
		return false;
	};
	command
		.argv
		.first()
		.and_then(|program| Path::new(program).file_name())
		.and_then(|name| name.to_str())
		.is_some_and(|name| name == NIX || name.starts_with(NIX_PREFIX))
}

pub(crate) fn untracked_warning(
	listing: &WorktreeListing,
	planned: &PlannedCheck,
	ready: &ReadyCheck,
) -> Option<Warning> {
	if !runs_nix(planned) {
		return None;
	}
	let unseen_list: Vec<&PathBuf> = listing
		.untracked_set
		.intersection(&ready.input_set)
		.collect();
	if unseen_list.is_empty() {
		return None;
	}
	let named_list: Vec<String> = unseen_list
		.iter()
		.take(NAMED_LIMIT)
		.map(|path| path.display().to_string())
		.collect();
	let named = named_list.join(" ");
	let more = match unseen_list.len().saturating_sub(NAMED_LIMIT) {
		0 => String::new(),
		count => format!(" +{count}"),
	};
	Some(Warning {
		help: Some(format!("git add --intent-to-add {named}")),
		message: format!("nix does not see untracked {named}{more}"),
		names_check: false,
	})
}
