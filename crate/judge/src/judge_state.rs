use std::collections::BTreeSet;
use std::path::PathBuf;

use finding::Parser;
use verdict::{JudgeEnd, Judgment, Subject};

use crate::CommandRequest;
use crate::answer::{Answer, CallEnd};
use crate::batch_verdict::BatchRule;
use crate::breakage::broken;
use crate::end_rank::stronger;
use crate::excluded_finding::ExcludedTally;
use crate::finding_rule::FindingRule;
use crate::skip_note::SkipNote;
use crate::tally::Tally;
use crate::target::{Target, takes_file};
use crate::uniform_failure::UniformFailure;
use crate::unit_failure::UnitFailure;
use crate::unread_remark::UnreadRemark;

const EXTRA_CALL_LIMIT: usize = 32;

pub(crate) struct JudgeState<'run> {
	end: JudgeEnd,
	extra_count: usize,
	is_cut: bool,
	left_out: ExcludedTally,
	request: &'run CommandRequest<'run>,
	rule: BatchRule,
	skip: SkipNote,
	tally: Tally,
	uniform: UniformFailure,
	unread: UnreadRemark,
}

impl<'run> JudgeState<'run> {
	fn cut_end(&self, text: &str) -> (JudgeEnd, String) {
		let program = self.request.command.argv.first();
		let (message, told) = program.zip(self.uniform.proof()).map_or_else(
			|| {
				let failed = match self.uniform.failed_list() {
					[] => String::new(),
					failed_list => format!(", these do: {names}", names = named(failed_list)),
				};
				let message = format!(
					"{EXTRA_CALL_LIMIT} runs were not enough to tell which files fail{failed}"
				);
				(message, text.to_owned())
			},
			|(name, (first, probed_list))| {
				let message = format!(
					"{name} fails the same way for each file tried alone ({probed}): {error}",
					error = first.message,
					probed = named(probed_list)
				);
				(message, first.text.clone())
			},
		);
		(JudgeEnd::Broken(broken(message)), told)
	}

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

	fn fail(&mut self, subject: &Subject, failure: UnitFailure) {
		self.tally.fail(subject.clone(), failure);
		self.tell_settled(subject);
	}

	pub(crate) fn finish(self, text: String) -> Judgment {
		let (end, told) = if self.is_cut && self.end == JudgeEnd::Judged {
			self.cut_end(&text)
		} else {
			(self.end, text)
		};
		let (failed_list, passed_list) = self.tally.finish(self.rule.finding);
		let is_passed = end == JudgeEnd::Judged && failed_list.is_empty();
		let (left_out_map, left_out_remark) = self.left_out.finish(self.request.check);
		Judgment {
			end,
			failed_list,
			left_out_map,
			note: self.skip.note().filter(|_| is_passed),
			passed_list,
			remark_list: self
				.unread
				.remark(&self.request.check.name)
				.into_iter()
				.chain(self.skip.remark(&self.request.check.name))
				.filter(|_| is_passed)
				.chain(left_out_remark)
				.collect(),
			text: told,
		}
	}

	pub(crate) fn is_over(&self) -> bool {
		self.is_cut || self.end != JudgeEnd::Judged
	}

	pub(crate) fn is_pointless(&self, target: &Target) -> bool {
		matches!(target, Target::Probe(_)) && !self.uniform.is_probing()
	}

	pub(crate) fn is_useless(&self) -> bool {
		self.uniform.proof().is_some()
	}

	pub(crate) fn is_waiting(&self, target: &Target) -> bool {
		self.uniform.is_probing() && !matches!(target, Target::Probe(_))
	}

	fn judge(&mut self, target: Target, answer: &Answer) -> Vec<Target> {
		let subject = match target {
			Target::Directory(directory) => Subject::Directory(directory),
			Target::FileList(batch) => return self.judge_batch(batch, answer),
			Target::Probe(file) => {
				self.uniform.probe(&file, answer);
				self.is_cut |= self.uniform.proof().is_some();
				return Vec::new();
			}
			Target::Project => Subject::Project,
		};
		self.left_out.add(subject.clone(), &answer.left_out);
		let has_failing = answer
			.finding_list
			.iter()
			.any(|finding| self.rule.finding.fails(finding));
		if answer.passed && !has_failing {
			self.pass(&subject);
		} else {
			self.fail(&subject, UnitFailure::of(answer));
		}
		Vec::new()
	}

	fn judge_batch(&mut self, batch: Vec<PathBuf>, answer: &Answer) -> Vec<Target> {
		let probe_list = self.uniform.add(&batch, answer);
		let verdict = self.rule.verdict(batch, answer);
		self.uniform.split(&verdict.rerun, &answer.text);
		for (file, failure) in verdict.failed_list {
			self.fail(&Subject::File(file), failure);
		}
		for file in verdict.passed_list {
			self.pass(&Subject::File(file));
		}
		let extra_list = self.extra_list(verdict.rerun);
		probe_list
			.into_iter()
			.map(Target::Probe)
			.chain(extra_list)
			.collect()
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
			left_out: ExcludedTally::default(),
			request,
			rule: BatchRule {
				finding: FindingRule {
					reads_tap: request.command.parser == Parser::Tap,
					warning_fails: request.command.warning_fails,
				},
				splits: takes_file(request),
			},
			skip: SkipNote::default(),
			tally: Tally::new(subject_set, variant_count),
			uniform: UniformFailure::new(request.command.parser == Parser::Tap),
			unread: UnreadRemark::default(),
		}
	}

	fn pass(&mut self, subject: &Subject) {
		self.tally.pass(subject.clone());
		self.tell_settled(subject);
	}

	pub(crate) fn settle(&mut self, target: Target, end: Option<CallEnd>) -> Vec<Target> {
		let Some(ended) = end else {
			return Vec::new();
		};
		let next_list = match ended.halt() {
			Err(answer) => {
				self.unread.add(answer.unread);
				self.skip.add(answer.skipped.as_deref());
				self.judge(target, &answer)
			}
			Ok(halt) => {
				self.end = stronger(self.end.clone(), halt);
				Vec::new()
			}
		};
		(self.request.progress)(self.tally.progress());
		next_list
	}

	fn tell_settled(&self, subject: &Subject) {
		let settled = self
			.tally
			.settled(subject, self.rule.finding, &self.left_out);
		if let Some(end) = settled {
			(self.request.settled)(end);
		}
	}
}

fn named(file_list: &[PathBuf]) -> String {
	file_list
		.iter()
		.map(|file| file.display().to_string())
		.collect::<Vec<_>>()
		.join(", ")
}
