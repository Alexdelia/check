use std::path::Path;

use environment::needed_program_list;
use setting::Check;
use workspace::Workspace;

use crate::{Block, PlanState, SkipReason};

const NIX_PROGRAM_LIST: [&str; 7] = [
	"nix",
	"nix-build",
	"nix-env",
	"nix-hash",
	"nix-instantiate",
	"nix-shell",
	"nix-store",
];

pub(crate) fn blocked_state(check: &Check, block: Block, workspace: &Workspace) -> PlanState {
	match &block {
		Block::MissingProgram(missing_list)
			if !workspace.is_strict && is_nix_missing(check, missing_list) =>
		{
			PlanState::Skipped(SkipReason::WithoutNix)
		}
		Block::MissingFile(_) | Block::MissingProgram(_) | Block::Shell => {
			PlanState::Blocked(block)
		}
	}
}

fn is_nix_missing(check: &Check, missing_list: &[String]) -> bool {
	needed_program_list(check).first().is_some_and(|first| {
		missing_list.contains(first)
			&& Path::new(first)
				.file_name()
				.is_some_and(|name| NIX_PROGRAM_LIST.iter().any(|known| name == *known))
	})
}
