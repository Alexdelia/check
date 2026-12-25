use std::env::current_dir;

use clap::builder::StyledStr;
use clap_complete::engine::{ArgValueCandidates, CompletionCandidate};

use crate::process_host::ProcessHost;
use crate::project_root::{ProjectRoot, SettingSource};

pub(crate) fn check_candidate() -> ArgValueCandidates {
	ArgValueCandidates::new(|| {
		current_dir()
			.ok()
			.map(ProcessHost::found_in)
			.and_then(|host| candidate_list(&host))
			.unwrap_or_default()
	})
}

fn candidate_list(host: &ProcessHost) -> Option<Vec<CompletionCandidate>> {
	let project = ProjectRoot::find(host)
		.ok()?
		.setting(&SettingSource::Worktree)
		.ok()?;
	Some(
		project
			.check_list
			.into_iter()
			.map(|check| {
				CompletionCandidate::new(check.name).help(check.description.map(StyledStr::from))
			})
			.collect(),
	)
}
