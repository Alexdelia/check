use std::collections::BTreeMap;
use std::rc::Rc;

use ui::{Prose, prose};

use crate::check_end::CheckEnd;
use crate::check_run::CheckRun;
use crate::flight_turn::duration_text;
use crate::message::message;
use crate::run_cut::CutReason;
use crate::run_hint::{RunHint, hinted};

pub(crate) struct CutNotice<'run> {
	pub end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	pub hint: RunHint<'run>,
	pub run: &'run CheckRun<'run>,
}

impl CutNotice<'_> {
	fn cut_list(&self) -> impl Iterator<Item = (&String, (usize, usize))> {
		self.end_map
			.iter()
			.filter_map(|(name, end)| Some((name, end.judged?)))
	}

	fn help(&self, reason: CutReason) -> Option<Prose> {
		let limit = self.run.cut.rule().limit?;
		if reason != CutReason::TimeLimit {
			return None;
		}
		let Some(name) = self.too_long() else {
			let command = self.hint.within(limit);
			return Some(prose!("{} goes on from here", hinted(&command)));
		};
		let text = format!(
			"{name} needs more than {limit} in 1 piece:",
			limit = duration_text(limit)
		);
		Some(prose!(
			"{} {}",
			message(&text),
			hinted(&self.hint.only(name))
		))
	}

	pub(crate) fn text(&self) -> Option<(String, Option<Prose>)> {
		let name_list: Vec<String> = self.cut_list().map(named).collect();
		let reason = self.run.cut.reason().filter(|_| !name_list.is_empty())?;
		let names = name_list.join(", ");
		let head = match reason {
			CutReason::FirstFailure => "not run after the first KO".to_owned(),
			CutReason::Interrupt => "not run, interrupted".to_owned(),
			CutReason::TimeLimit => format!(
				"not run within {limit}",
				limit = duration_text(self.run.cut.rule().limit.unwrap_or_default())
			),
		};
		Some((format!("{head}: {names}"), self.help(reason)))
	}

	fn too_long(&self) -> Option<&str> {
		let started_set = self.run.started_set.borrow();
		let (name, (done, _)) = self
			.cut_list()
			.find(|(name, _)| started_set.contains(*name))?;
		(started_set.len() == 1 && done == 0).then_some(name)
	}
}

fn named((name, (done, total)): (&String, (usize, usize))) -> String {
	if done == 0 || total < 2 {
		name.clone()
	} else if done == total {
		format!("{name} ({done} judged)")
	} else {
		format!("{name} ({done} of {total} judged)")
	}
}
