use std::sync::Arc;

use rustix::event::Timespec;

use crate::path_use::Moment;
use crate::watch::cut::{Division, PartView};
use crate::watch::finding::Finding;
use crate::watch::memory::Memory;
use crate::watch::noted_call::Start;
use crate::watch::question::Question;
use crate::watch::rule_desk::{AskedStart, RuleDesk};
use crate::watch::start_seed::start_seed;

const PATIENCE: Timespec = Timespec {
	tv_nsec: 0,
	tv_sec: 1,
};

#[derive(Debug)]
pub(crate) struct Cutter {
	mark: Option<Vec<u8>>,
	part_view: Option<PartView>,
	rule_desk: Option<RuleDesk>,
}

#[derive(Debug)]
pub(crate) struct Undecided;

impl Cutter {
	pub(crate) fn is_mark(&self, question: &Question, memory: &mut Memory) -> bool {
		self.mark
			.as_ref()
			.is_some_and(|mark| question.error_text(memory, mark.len()).as_ref() == Some(mark))
	}

	fn is_start(&self, question: &Question, finding_list: &[Finding]) -> bool {
		self.part_view.is_some()
			&& question.is_execution()
			&& finding_list
				.iter()
				.any(|finding| finding.has_moment(Moment::Read))
	}

	pub(crate) const fn keeps_findings(&self) -> bool {
		self.mark.is_some() || self.part_view.is_some()
	}

	pub(crate) fn new(division: &Division) -> Self {
		Self {
			mark: division.mark.clone(),
			part_view: division.view(),
			rule_desk: division
				.cut
				.as_ref()
				.and_then(|cut| cut.start_rule.clone())
				.map(|rule| RuleDesk::new(rule, PATIENCE)),
		}
	}

	pub(crate) const fn part_view(&self) -> Option<&PartView> {
		self.part_view.as_ref()
	}

	pub(crate) fn start(
		&self,
		question: &Question,
		finding_list: &[Finding],
		memory: &mut Memory,
		kin_of: impl FnOnce(u32) -> Option<(u32, u32)>,
	) -> Result<Option<Start>, Undecided> {
		if !self.is_start(question, finding_list) {
			return Ok(None);
		}
		let program = Arc::new(question.program(memory).map_err(|_unread| Undecided)?);
		let is_apart = match &self.rule_desk {
			Some(desk) => {
				let (process, parent) = kin_of(question.found().thread).ok_or(Undecided)?;
				desk.answer(AskedStart {
					argument_list: program.argument_list.clone(),
					parent,
					process,
				})
				.ok_or(Undecided)?
			}
			None => false,
		};
		Ok(Some(Start {
			is_apart,
			program,
			seed: start_seed(question.found().thread),
		}))
	}
}
