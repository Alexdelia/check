use std::iter;

use verdict::Subject;

use crate::path_text::path_text;
use crate::{Plan, PlanState, PlannedCheck, ReadyCheck};

pub(crate) fn outcome_list(plan: &Plan) -> Vec<String> {
	plan.check_list.iter().map(outcome).collect()
}

pub(crate) fn ready<'plan>(plan: &'plan Plan, name: &str) -> &'plan ReadyCheck {
	match &planned(plan, name).state {
		PlanState::Ready(ready) => ready,
		other @ (PlanState::Blocked(_) | PlanState::Skipped(_)) => panic!("{name}: {other:?}"),
	}
}

pub(crate) fn planned<'plan>(plan: &'plan Plan, name: &str) -> &'plan PlannedCheck {
	plan.check_list
		.iter()
		.find(|planned| planned.check.name == name)
		.unwrap()
}

pub(crate) fn run_list(plan: &Plan, name: &str) -> Vec<String> {
	ready(plan, name)
		.run_list
		.iter()
		.map(|unit| subject_text(&unit.subject))
		.collect()
}

fn outcome(planned: &PlannedCheck) -> String {
	let name = &planned.check.name;
	match &planned.state {
		PlanState::Blocked(block) => format!("{name} blocked {block:?}"),
		PlanState::Ready(ready) => {
			let passed = (!ready.passed_list.is_empty())
				.then(|| format!(" passed {count}", count = ready.passed_list.len()));
			let failed = ready.failed_list.iter().map(|failed| {
				format!(" failed {subject}", subject = subject_text(&failed.subject))
			});
			let run = ready
				.run_list
				.iter()
				.map(|unit| format!(" run {subject}", subject = subject_text(&unit.subject)));
			let reason = ready.reason.iter().map(|reason| format!(": {reason}"));
			iter::once(name.clone())
				.chain(passed)
				.chain(failed)
				.chain(run)
				.chain(reason)
				.collect()
		}
		PlanState::Skipped(reason) => format!("{name} skipped {reason:?}"),
	}
}

fn subject_text(subject: &Subject) -> String {
	match subject {
		Subject::Directory(path) => format!("{path}/", path = path_text(path)),
		Subject::File(path) => path_text(path),
		Subject::Project => "project".to_owned(),
	}
}
