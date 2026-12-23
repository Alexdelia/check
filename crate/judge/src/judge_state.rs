use std::collections::BTreeSet;
use std::path::PathBuf;

use verdict::{JudgeEnd, Judgment, Subject};

use crate::CommandRequest;
use crate::answer::{Answer, CallEnd};
use crate::batch_verdict::BatchRule;
use crate::breakage::broken;
use crate::end_rank::stronger;
use crate::finding_rule::FindingRule;
use crate::tally::Tally;
use crate::target::{Target, takes_file};
use crate::unit_failure::UnitFailure;

const EXTRA_CALL_LIMIT: usize = 32;

pub(crate) struct JudgeState<'run> {
	end: JudgeEnd,
	extra_count: usize,
	is_cut: bool,
	request: &'run CommandRequest<'run>,
	rule: BatchRule,
	tally: Tally,
}

impl<'run> JudgeState<'run> {
	fn extra_list(&mut self, next_list: Vec<Vec<PathBuf>>) -> Vec<Target> {
		let left = EXTRA_CALL_LIMIT.saturating_sub(self.extra_count);
		self.is_cut |= next_list.len() > left;
		let extra_list: Vec<Target> = next_list
			.into_iter()
			.take(left)
			.map(Target::FileList)
			.collect();
		self.extra_count = self.extra_count.saturating_add(extra_list.len());
		extra_list
	}

	pub(crate) fn finish(self, text: String) -> Judgment {
		let end = if self.is_cut && self.end == JudgeEnd::Judged {
			JudgeEnd::Broken(broken(format!(
				"{EXTRA_CALL_LIMIT} runs were not enough to tell which files fail"
			)))
		} else {
			self.end
		};
		let (failed_list, passed_list) = self.tally.finish(self.rule.finding);
		Judgment {
			end,
			failed_list,
			note: None,
			passed_list,
			text,
		}
	}

	pub(crate) fn is_over(&self) -> bool {
		self.is_cut || self.end != JudgeEnd::Judged
	}

	fn judge(&mut self, target: Target, answer: &Answer) -> Vec<Target> {
		let subject = match target {
			Target::Directory(directory) => Subject::Directory(directory),
			Target::FileList(batch) => return self.judge_batch(batch, answer),
			Target::Project => Subject::Project,
		};
		let has_failing = answer
			.finding_list
			.iter()
			.any(|finding| self.rule.finding.fails(finding));
		if answer.passed && !has_failing {
			self.tally.pass(subject);
		} else {
			self.tally.fail(subject, UnitFailure::of(answer));
		}
		Vec::new()
	}

	fn judge_batch(&mut self, batch: Vec<PathBuf>, answer: &Answer) -> Vec<Target> {
		let verdict = self.rule.verdict(batch, answer);
		for (file, failure) in verdict.failed_list {
			self.tally.fail(Subject::File(file), failure);
		}
		for file in verdict.passed_list {
			self.tally.pass(Subject::File(file));
		}
		self.extra_list(verdict.next_list)
	}

	pub(crate) fn new(
		request: &'run CommandRequest<'run>,
		subject_set: &BTreeSet<Subject>,
		variant_count: usize,
	) -> Self {
		Self {
			end: JudgeEnd::Judged,
			extra_count: 0,
			is_cut: false,
			request,
			rule: BatchRule {
				finding: FindingRule {
					warning_fails: request.command.warning_fails,
				},
				splits: takes_file(request),
			},
			tally: Tally::new(subject_set, variant_count),
		}
	}

	pub(crate) fn settle(&mut self, target: Target, end: Option<CallEnd>) -> Vec<Target> {
		let Some(ended) = end else {
			return Vec::new();
		};
		let next_list = match ended.halt() {
			Err(answer) => self.judge(target, &answer),
			Ok(halt) => {
				self.end = stronger(self.end.clone(), halt);
				Vec::new()
			}
		};
		(self.request.progress)(self.tally.progress());
		next_list
	}
}
