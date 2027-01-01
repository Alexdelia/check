use std::path::Path;
use std::time::Duration;

use capture::{Call, both, parallel_map};

use crate::answer::Answer;
use crate::git::Git;
use crate::plan::Plan;
use crate::runner::{Ended, Signal};
use crate::start_count::StartCount;
use crate::step::{Disturbance, Question, StopSignal};
use crate::trouble::Attempt;

const PERCENT: u64 = 100;

#[derive(Clone, Copy)]
pub(crate) struct Asker<'run> {
	pub check: &'run Path,
	pub git: Git<'run>,
	pub plan: &'run Plan,
	pub start_count: &'run StartCount,
}

impl Asker<'_> {
	pub(crate) fn answer(&self, question: Question) -> Attempt<Answer> {
		let answer = self.uncounted(question)?;
		Ok(Answer {
			start_map: self.start_count.taken()?,
			..answer
		})
	}

	fn call(&self, question: Question) -> Call {
		if question == Question::Commit {
			return self.git.place.call("git").argument_list([
				"commit",
				"--allow-empty",
				"--quiet",
				"--message=campaign step",
			]);
		}
		self.git
			.place
			.call(self.check)
			.argument_list(question.option_list())
	}

	fn commit_answer(&self, ended: &Ended, before: &str) -> Attempt<Answer> {
		let report_call = self
			.git
			.place
			.call(self.check)
			.argument_list(["report", "--json"]);
		let report = self.git.runner.run(&report_call)?;
		self.git.run(&["reset", "--soft", "--quiet", before])?;
		Ok(Answer::of_commit(ended, &report, self.plan))
	}

	pub(crate) fn disturbed(
		&self,
		disturbance: &Disturbance,
		question: Question,
		typical_ms: u64,
	) -> Attempt<Vec<Answer>> {
		let asked = if question == Question::Commit {
			Question::Staged
		} else {
			question
		};
		match disturbance {
			Disturbance::Again => self.answer(question).map(|answer| vec![answer]),
			Disturbance::Beside(count) => {
				let turn_list: Vec<usize> = (0..*count).collect();
				let mut answer_list = parallel_map(*count, &turn_list, |_| self.uncounted(asked))
					.into_iter()
					.collect::<Attempt<Vec<_>>>()?;
				if let Some(first) = answer_list.first_mut() {
					first.start_map = self.start_count.taken()?;
				}
				Ok(answer_list)
			}
			Disturbance::Edit(edit) => {
				let (answer, edited) = both(
					|| self.answer(question),
					|| {
						self.git.runner.pause(moment(typical_ms, edit.percent))?;
						edit.change_list
							.iter()
							.try_for_each(|change| change.apply(&self.git))
					},
				);
				edited?;
				answer.map(|known| vec![known])
			}
			Disturbance::Nothing => Ok(Vec::new()),
			Disturbance::Stop(stopped) => {
				let ended = self.git.runner.stopped(
					&self.call(asked),
					signal_of(stopped.signal),
					moment(typical_ms, stopped.percent),
				)?;
				drop(self.start_count.taken()?);
				Ok(vec![Answer::of(&ended, self.plan)])
			}
		}
	}

	pub(crate) fn forced(&self, question: Question, name: Option<&str>) -> Attempt<Answer> {
		let call = self
			.git
			.place
			.call(self.check)
			.argument_list(question.option_list())
			.argument("--force")
			.argument_list(name);
		let ended = self.git.runner.run(&call)?;
		drop(self.start_count.taken()?);
		Ok(Answer::of(&ended, self.plan))
	}

	fn uncounted(&self, question: Question) -> Attempt<Answer> {
		if question != Question::Commit {
			let ended = self.git.runner.run(&self.call(question))?;
			return Ok(Answer::of(&ended, self.plan));
		}
		let before = self.git.text(&["rev-parse", "HEAD"])?;
		let ended = self.git.runner.run(&self.call(question))?;
		self.commit_answer(&ended, &before)
	}

	pub(crate) fn uncounted_answer(self, question: Question) -> Attempt<Answer> {
		let answer = self.uncounted(question)?;
		drop(self.start_count.taken()?);
		Ok(answer)
	}
}

pub(crate) fn moment(typical_ms: u64, percent: u32) -> Duration {
	let wait = typical_ms
		.saturating_mul(u64::from(percent))
		.checked_div(PERCENT)
		.unwrap_or_default();
	Duration::from_millis(wait.max(1))
}

const fn signal_of(signal: StopSignal) -> Signal {
	match signal {
		StopSignal::Interrupt => Signal::Interrupt,
		StopSignal::Kill => Signal::Kill,
		StopSignal::Terminate => Signal::Terminate,
	}
}
