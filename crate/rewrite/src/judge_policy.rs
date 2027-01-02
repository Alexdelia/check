use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use clock::Clock;
use policy::{FileState, Policy};

use crate::policy_pass::PolicyPass;
use crate::{Reader, Rewrite};

#[derive(Clone, Debug)]
pub struct PolicyTask {
	pub path_list: Vec<PathBuf>,
	pub policy: Policy,
	pub state_map: BTreeMap<PathBuf, FileState>,
}

#[derive(Clone, Debug)]
pub struct PolicyRewrite {
	pub duration: Duration,
	pub rewrite: Rewrite,
}

#[must_use]
pub fn judge_policy(
	task_list: &[PolicyTask],
	reader: &Reader,
	thread_count: usize,
	clock: &dyn Clock,
) -> Vec<PolicyRewrite> {
	let mut ledger_map = PolicyPass::new(task_list, reader, clock).ledger_map(thread_count);
	task_list
		.iter()
		.enumerate()
		.map(|(task, _)| ledger_map.remove(&task).unwrap_or_default().finish())
		.collect()
}
