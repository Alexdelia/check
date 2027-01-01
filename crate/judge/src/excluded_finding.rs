use std::collections::{BTreeMap, BTreeSet};

use once::Key;
use setting::Check;
use verdict::{Remark, Subject};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Excluded {
	pub finding_set: BTreeSet<Key>,
	pub obstacle: Option<Obstacle>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Obstacle {
	Exit(i32),
	Line(String),
}

#[derive(Debug, Default)]
pub(crate) struct ExcludedTally {
	finding_map: BTreeMap<Subject, BTreeSet<Key>>,
	obstacle: Option<Obstacle>,
}

impl ExcludedTally {
	pub(crate) fn add(&mut self, subject: Subject, left_out: &Excluded) {
		if left_out.finding_set.is_empty() {
			return;
		}
		self.finding_map
			.entry(subject)
			.or_default()
			.extend(&left_out.finding_set);
		if self.obstacle.is_none() {
			self.obstacle.clone_from(&left_out.obstacle);
		}
	}

	pub(crate) fn finish(
		self,
		check: &Check,
	) -> (BTreeMap<Subject, BTreeSet<Key>>, Option<Remark>) {
		let count = self
			.finding_map
			.values()
			.flatten()
			.collect::<BTreeSet<_>>()
			.len();
		let remark = (count > 0).then(|| explained(&check.name, count, self.obstacle));
		(self.finding_map, remark)
	}

	pub(crate) fn of(&self, subject: &Subject) -> BTreeSet<Key> {
		self.finding_map.get(subject).cloned().unwrap_or_default()
	}
}

fn explained(name: &str, count: usize, obstacle: Option<Obstacle>) -> Remark {
	let plain = Remark::left_out(name, count);
	match obstacle {
		None => plain,
		Some(Obstacle::Exit(code)) => Remark {
			help: Some(format!(
				"[check.{name}] finding_exit = [{code}] lets them pass, if the tool ends with {code} only when it judged everything"
			)),
			message: format!(
				"{told}, exit code {code} fails all the same",
				told = plain.message
			),
		},
		Some(Obstacle::Line(line)) => Remark {
			help: None,
			message: format!(
				"{told}, it fails for a line that is no finding: {line}",
				told = plain.message
			),
		},
	}
}
