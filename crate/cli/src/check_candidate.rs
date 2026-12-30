use std::env::current_dir;

use clap::builder::StyledStr;
use clap_complete::engine::{ArgValueCandidates, CompletionCandidate};

use crate::process_host::ProcessHost;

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
	let found = host.found_setting(&host.worktree_request(None)).ok()?;
	Some(
		found
			.project
			.check_list
			.into_iter()
			.map(|check| {
				CompletionCandidate::new(check.name).help(check.description.map(StyledStr::from))
			})
			.collect(),
	)
}
