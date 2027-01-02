use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

use finding::Finding;
use plan::{PlanState, PlannedCheck, ReadyCheck};
use rewrite::Unsettled;
use setting::Kind;
use ui::{Notice, prose};
use workspace::Target;

use crate::check_end::{CheckEnd, Verdict};
use crate::check_run::CheckRun;
use crate::finding_view::UNFORMATTED;
use crate::message::message;
use crate::repair_refusal::refusal_list;
use crate::run_hint::{RunHint, hinted, shortened};
use crate::staged_part::partly_staged_list;

pub(crate) struct RepairHint<'run> {
	pub end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	pub hint: RunHint<'run>,
	pub run: &'run CheckRun<'run>,
}

struct Repairable<'run> {
	finding_list: &'run [Finding],
	is_open: bool,
	name: &'run str,
	ready: &'run ReadyCheck,
	unwritten_list: Vec<Unsettled>,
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

	fn repairable<'hint>(
		&self,
		planned: &'hint PlannedCheck,
		ready: &'hint ReadyCheck,
		end: &'hint CheckEnd,
	) -> Repairable<'hint> {
		let name = &planned.check.name;
		let reported_list: Vec<Option<&PathBuf>> = repairable_finding_list(planned, end)
			.map(|finding| finding.path.as_ref())
			.collect();
		let path_set: BTreeSet<PathBuf> =
			reported_list.iter().copied().flatten().cloned().collect();
		let path_list: Vec<PathBuf> = path_set
			.into_iter()
			.filter(|path| !planned.check.file.is_unsure(path))
			.collect();
		let workspace = &self.run.opened.workspace;
		let unwritten_list: Vec<Unsettled> = refusal_list(workspace, &ready.held_map, &path_list)
			.unwrap_or_default()
			.into_iter()
			.zip(&path_list)
			.filter_map(|(refusal, path)| {
				Some(Unsettled {
					cause: refusal?,
					name_list: vec![name.clone()],
					path: path.clone(),
				})
			})
			.collect();
		Repairable {
			finding_list: &end.finding_list,
			is_open: reported_list.is_empty()
				|| reported_list.contains(&None)
				|| unwritten_list.len() < path_list.len(),
			name,
			ready,
			unwritten_list: if matches!(planned.check.kind, Kind::Command(_)) {
				unwritten_list
			} else {
				Vec::new()
			},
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
					PlanState::Ready(ready) if can_repair(planned, end) => {
						Some(self.repairable(planned, ready, end))
					}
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
				self.tell_unwritten(repairable);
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
				.filter(|repairable| repairable.is_open && self.is_untried(repairable)),
		);
		let Some(command) = self.hint.fix().filter(|_| !name_list.is_empty()) else {
			return;
		};
		if self.tell_partly_staged(&repairable_list, &command) {
			return;
		}
		let then = match &self.hint.request.open.target {
			Target::Commit(revision) => format!(
				"{name_list}, then commit what it wrote: {id} stays as it is",
				id = shortened(revision)
			),
			Target::Index(_) | Target::Message(_) | Target::Worktree => name_list,
		};
		self.run.warn_run(&Notice::from(prose!(
			"{} repairs {}",
			hinted(&command),
			message(&then)
		)));
	}

	fn tell_partly_staged(&self, repairable_list: &[Repairable<'_>], command: &[String]) -> bool {
		let path_set: BTreeSet<PathBuf> = repairable_list
			.iter()
			.flat_map(|repairable| repairable.finding_list)
			.filter_map(|finding| finding.path.clone())
			.collect();
		let path_list: Vec<PathBuf> = path_set.into_iter().collect();
		let partly_list = partly_staged_list(&self.run.opened.workspace, &path_list);
		for path in &partly_list {
			let name = path.display().to_string();
			self.run.warn_run(&Notice::from(prose!(
				"{} is partly staged: {}, then {}",
				message(&name),
				hinted(command),
				hinted(&["git", "add", "-p", &name].map(str::to_owned))
			)));
		}
		!partly_list.is_empty()
	}

	fn tell_unwritten(&self, repairable: &Repairable<'_>) {
		for unwritten in &repairable.unwritten_list {
			let text = format!(
				"{path}: {message}",
				message = unwritten.message(),
				path = unwritten.path.display()
			);
			self.run
				.warn_run(&Notice::from(prose!("{}", message(&text))));
		}
	}
}

fn can_repair(planned: &PlannedCheck, end: &CheckEnd) -> bool {
	let is_repairing = match &planned.check.kind {
		Kind::Command(command) => {
			command.fix.is_some()
				&& (!command.parser.tells_repair()
					|| repairable_finding_list(planned, end).next().is_some())
		}
		Kind::Format(_) => repairable_finding_list(planned, end).next().is_some(),
		Kind::Policy(policy) => policy.repairs(),
		Kind::Test(_) => false,
	};
	is_repairing && matches!(end.verdict, Verdict::Failed)
}

fn repairable_finding_list<'run>(
	planned: &'run PlannedCheck,
	end: &'run CheckEnd,
) -> impl Iterator<Item = &'run Finding> {
	end.finding_list
		.iter()
		.filter(|finding| match &planned.check.kind {
			Kind::Command(command) => finding.is_repairable || !command.parser.tells_repair(),
			Kind::Format(_) => finding.message == UNFORMATTED,
			Kind::Policy(_) | Kind::Test(_) => true,
		})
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
