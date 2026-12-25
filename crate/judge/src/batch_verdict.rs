use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use finding::Finding;

use crate::answer::Answer;
use crate::finding_rule::FindingRule;
use crate::finding_text::finding_list_text;
use crate::unit_failure::UnitFailure;

const SHARED_TEXT_LIMIT: usize = 16 * 1024;

#[derive(Clone, Debug, Default)]
pub(crate) struct BatchVerdict {
	pub failed_list: Vec<(PathBuf, UnitFailure)>,
	pub passed_list: Vec<PathBuf>,
	pub rerun: Vec<Vec<PathBuf>>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BatchRule {
	pub finding: FindingRule,
	pub splits: bool,
}

struct NamedFinding<'answer> {
	answer: &'answer Answer,
	failing_set: HashSet<&'answer Path>,
	finding_map: HashMap<&'answer Path, Vec<Finding>>,
	is_explained: bool,
}

impl BatchRule {
	pub(crate) fn verdict(self, batch: Vec<PathBuf>, answer: &Answer) -> BatchVerdict {
		let named = NamedFinding::read(self.finding, &batch, answer);
		let is_alone = batch.len() == 1;
		let (named_list, rest): (Vec<PathBuf>, Vec<PathBuf>) = batch
			.into_iter()
			.partition(|file| named.failing_set.contains(file.as_path()));
		if is_alone && !(answer.passed && named.is_explained && named_list.is_empty()) {
			return BatchVerdict::whole([named_list, rest].concat(), answer);
		}
		if answer.passed && named.is_explained {
			return BatchVerdict {
				failed_list: named.failed_list(named_list),
				passed_list: rest,
				..BatchVerdict::default()
			};
		}
		if !self.splits {
			return if named_list.is_empty() {
				BatchVerdict::whole(rest, answer)
			} else {
				BatchVerdict {
					failed_list: named.failed_list(named_list),
					..BatchVerdict::default()
				}
			};
		}
		BatchVerdict {
			rerun: if named_list.is_empty() {
				named.half_list(rest)
			} else {
				Vec::from_iter((!rest.is_empty()).then_some(rest))
			},
			failed_list: named.failed_list(named_list),
			passed_list: Vec::new(),
		}
	}
}

impl BatchVerdict {
	fn whole(file_list: Vec<PathBuf>, answer: &Answer) -> Self {
		Self {
			failed_list: file_list
				.into_iter()
				.map(|file| (file, UnitFailure::of(answer)))
				.collect(),
			..Self::default()
		}
	}
}

impl<'answer> NamedFinding<'answer> {
	fn failed_list(&self, file_list: Vec<PathBuf>) -> Vec<(PathBuf, UnitFailure)> {
		file_list
			.into_iter()
			.map(|file| {
				let finding_list = self
					.finding_map
					.get(file.as_path())
					.cloned()
					.unwrap_or_default();
				let failure = UnitFailure {
					code: self.answer.code,
					text: self.text(&finding_list),
					finding_list,
				};
				(file, failure)
			})
			.collect()
	}

	fn half_list(&self, batch: Vec<PathBuf>) -> Vec<Vec<PathBuf>> {
		let (mut suspect_list, mut rest): (Vec<PathBuf>, Vec<PathBuf>) = batch
			.into_iter()
			.partition(|file| self.finding_map.contains_key(file.as_path()));
		if suspect_list.is_empty() || rest.is_empty() {
			rest.append(&mut suspect_list);
			suspect_list = rest.split_off(rest.len().div_ceil(2));
		}
		vec![rest, suspect_list]
	}

	fn read(rule: FindingRule, batch: &[PathBuf], answer: &'answer Answer) -> Self {
		let batch_set: HashSet<&Path> = batch.iter().map(PathBuf::as_path).collect();
		let mut named = Self {
			answer,
			failing_set: HashSet::new(),
			finding_map: HashMap::new(),
			is_explained: true,
		};
		for finding in &answer.finding_list {
			let owner = finding
				.path
				.as_deref()
				.filter(|path| batch_set.contains(path));
			if let Some(file) = owner {
				named
					.finding_map
					.entry(file)
					.or_default()
					.push(finding.clone());
			}
			if rule.fails(finding) {
				named.is_explained &= owner.is_some();
				named.failing_set.extend(owner);
			}
		}
		named
	}

	fn text(&self, finding_list: &[Finding]) -> String {
		if self.answer.text.len() > SHARED_TEXT_LIMIT {
			finding_list_text(finding_list)
		} else {
			self.answer.text.clone()
		}
	}
}
