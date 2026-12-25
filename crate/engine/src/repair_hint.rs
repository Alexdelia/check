use std::collections::BTreeMap;
use std::rc::Rc;

use finding::Finding;
use plan::{PlanState, PlannedCheck, ReadyCheck};
use setting::Kind;
use ui::{Notice, prose};

use crate::check_end::{CheckEnd, Verdict};
use crate::check_run::CheckRun;
use crate::finding_view::UNFORMATTED;
use crate::message::message;
use crate::run_hint::{RunHint, hinted};

pub(crate) struct RepairHint<'run> {
	pub end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	pub hint: RunHint<'run>,
	pub run: &'run CheckRun<'run>,
}

struct Repairable<'run> {
	finding_list: &'run [Finding],
	name: &'run str,
	ready: &'run ReadyCheck,
}

impl RepairHint<'_> {
	fn is_untried(&self, repairable: &Repairable<'_>) -> bool {
		!self
			.run
			.opened
			.store
			.is_repair_tried(
				&repairable.ready.identity,
				repairable.finding_list,
				self.run.session.clock().now(),
			)
			.unwrap_or(false)
	}

	fn keep_tried(&self, repairable: &Repairable<'_>) {
		let written = self
			.run
			.opened
			.store
			.keep_tried_repair(&repairable.ready.identity, repairable.finding_list);
		if let Err(error) = written {
			self.run.warn_cache(&error);
		}
	}

	fn repairable_list(&self) -> Vec<Repairable<'_>> {
		self.run
			.opened
			.check_list
			.iter()
			.filter_map(|planned| {
				let end = self.end_map.get(&planned.check.name)?;
				match &planned.state {
					PlanState::Ready(ready) if can_repair(planned, end) => Some(Repairable {
						finding_list: &end.finding_list,
						name: &planned.check.name,
						ready,
					}),
					PlanState::Blocked(_) | PlanState::Ready(_) | PlanState::Skipped(_) => None,
				}
			})
			.collect()
	}

	pub(crate) fn tell(&self) {
		let repairable_list = self.repairable_list();
		if self.hint.request.fix {
			for repairable in &repairable_list {
				self.keep_tried(repairable);
			}
			let name_list = joined_name(repairable_list.iter());
			if !name_list.is_empty() {
				self.run.warn_run(&Notice::from(prose!(
					"--fix did not repair all of {}",
					message(&name_list)
				)));
			}
			return;
		}
		let name_list = joined_name(
			repairable_list
				.iter()
				.filter(|repairable| self.is_untried(repairable)),
		);
		let Some(command) = self.hint.fix().filter(|_| !name_list.is_empty()) else {
			return;
		};
		self.run.warn_run(&Notice::from(prose!(
			"{} repairs {}",
			hinted(&command),
			message(&name_list)
		)));
	}
}

pub(crate) fn can_repair(planned: &PlannedCheck, end: &CheckEnd) -> bool {
	matches!(end.verdict, Verdict::Failed)
		&& match &planned.check.kind {
			Kind::Command(command) => {
				command.fix.is_some()
					&& (!command.parser.tells_repair()
						|| end.finding_list.iter().any(|finding| finding.is_repairable))
			}
			Kind::Format(_) => end
				.finding_list
				.iter()
				.any(|finding| finding.message == UNFORMATTED),
			Kind::Policy(policy) => policy.repairs(),
			Kind::Test(_) => false,
		}
}

fn joined_name<'run, L>(repairable_list: L) -> String
where
	L: Iterator<Item = &'run Repairable<'run>>,
{
	repairable_list
		.map(|repairable| repairable.name)
		.collect::<Vec<_>>()
		.join(" ")
}
