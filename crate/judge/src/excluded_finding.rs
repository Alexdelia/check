use std::collections::BTreeMap;

use setting::Check;
use verdict::{Remark, Subject};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Excluded {
	pub count: usize,
	pub obstacle: Option<Box<Obstacle>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Obstacle {
	Exit(i32),
	Line(String),
}

#[derive(Debug, Default)]
pub(crate) struct ExcludedTally {
	count_map: BTreeMap<Subject, usize>,
	obstacle: Option<Obstacle>,
}

impl ExcludedTally {
	pub(crate) fn add(&mut self, subject: Subject, left_out: &Excluded) {
		if left_out.count == 0 {
			return;
		}
		let count = self.count_map.entry(subject).or_default();
		*count = count.saturating_add(left_out.count);
		if self.obstacle.is_none() {
			self.obstacle = left_out.obstacle.as_deref().cloned();
		}
	}

	pub(crate) fn finish(self, check: &Check) -> (BTreeMap<Subject, usize>, Option<Remark>) {
		let count = self.count_map.values().sum();
		let remark = (count > 0).then(|| explained(&check.name, count, self.obstacle));
		(self.count_map, remark)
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
