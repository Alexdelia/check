use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use verdict::{Breakage, FailedUnit, Failure, JudgeEnd, JudgeProgress, Judgment, Subject, UnitEnd};

use crate::difference::difference;
use crate::judged_file::JudgedFile;
use crate::{FileChange, Rewrite};

#[derive(Debug)]
pub(crate) struct Ledger {
	change_list: Vec<FileChange>,
	command_list: Vec<String>,
	end: JudgeEnd,
	failed_list: Vec<FailedUnit>,
	last_word: String,
	passed_list: Vec<Subject>,
	told_failed: usize,
	told_passed: usize,
	total: usize,
}

impl Ledger {
	pub(crate) fn command(&mut self, text: String) {
		if !self.command_list.contains(&text) {
			self.command_list.push(text);
		}
	}

	pub(crate) fn compare(&mut self, file: &JudgedFile, content: Vec<u8>) {
		if content == file.content {
			self.pass(&file.path);
			return;
		}
		let finding = difference(&file.path, &file.content, &content);
		self.fail(FailedUnit {
			failure: Failure {
				text: format!(
					"{place}: {message}",
					message = finding.message,
					place = finding.place()
				),
				finding_list: vec![finding],
				..Failure::default()
			},
			group: Arc::default(),
			is_proven: true,
			subject: Subject::File(file.path.clone()),
		});
		self.change_list.push(FileChange {
			content,
			judged: file.content.clone(),
			path: file.path.clone(),
		});
	}

	pub(crate) fn end(&mut self, end: JudgeEnd, last_word: String) {
		if rank(&end) > rank(&self.end) {
			self.end = end;
			self.last_word = last_word;
		}
	}

	pub(crate) const fn expect(&mut self, total: usize) {
		self.total = total;
	}

	pub(crate) fn fail(&mut self, unit: FailedUnit) {
		self.failed_list.push(unit);
	}

	pub(crate) fn finish(mut self) -> Rewrite {
		self.change_list
			.sort_by(|left, right| left.path.cmp(&right.path));
		self.failed_list
			.sort_by(|left, right| left.subject.cmp(&right.subject));
		self.passed_list.sort();
		Rewrite {
			judgment: Judgment {
				text: self.text(),
				end: self.end,
				failed_list: self.failed_list,
				left_out_map: BTreeMap::new(),
				note: None,
				passed_list: self.passed_list,
				remark_list: Vec::new(),
			},
			change_list: self.change_list,
		}
	}

	pub(crate) const fn new() -> Self {
		Self {
			change_list: Vec::new(),
			command_list: Vec::new(),
			end: JudgeEnd::Judged,
			failed_list: Vec::new(),
			last_word: String::new(),
			passed_list: Vec::new(),
			told_failed: 0,
			told_passed: 0,
			total: 0,
		}
	}

	pub(crate) fn pass(&mut self, path: &Path) {
		self.passed_list.push(Subject::File(path.to_path_buf()));
	}

	pub(crate) fn progress(&self) -> JudgeProgress {
		let failed = self.failed_list.len();
		let done = count(self.passed_list.len().saturating_add(failed));
		JudgeProgress {
			done,
			failed: count(failed),
			kept: done,
			total: count(self.total),
		}
	}

	fn text(&self) -> String {
		self.command_list
			.iter()
			.chain(self.failed_list.iter().map(|unit| &unit.failure.text))
			.chain([&self.last_word])
			.filter(|text| !text.is_empty())
			.map(String::as_str)
			.collect::<Vec<_>>()
			.join("\n")
	}

	pub(crate) fn untold_list(&mut self) -> Vec<UnitEnd> {
		let failed_list = self.failed_list.iter().skip(self.told_failed);
		let passed_list = self.passed_list.iter().skip(self.told_passed);
		let untold_list = failed_list
			.cloned()
			.map(UnitEnd::Failed)
			.chain(passed_list.cloned().map(|subject| UnitEnd::Passed {
				left_out_set: BTreeSet::new(),
				subject,
			}))
			.collect();
		self.told_failed = self.failed_list.len();
		self.told_passed = self.passed_list.len();
		untold_list
	}
}

pub(crate) const fn breakage(message: String) -> JudgeEnd {
	JudgeEnd::Broken(Breakage {
		help: None,
		message,
		missing_program: None,
	})
}

fn count(length: usize) -> u64 {
	u64::try_from(length).unwrap_or(u64::MAX)
}

const fn rank(end: &JudgeEnd) -> u8 {
	match end {
		JudgeEnd::Broken(_) => 1,
		JudgeEnd::Judged => 0,
		JudgeEnd::Stopped => 3,
		JudgeEnd::TimedOut => 2,
	}
}
