use crate::asker::Asker;
use crate::difference::{Difference, DifferenceKind};
use crate::plan::PlainCheck;
use crate::step::Question;
use crate::tree_state::TreeState;
use crate::trouble::Attempt;
use crate::truth::{PlainEnd, PlainMap, PlainVerdict, Truth};

pub(crate) struct Resolution<'step, 'run> {
	pub asker: Asker<'run>,
	pub is_fresh_made: bool,
	pub question: Question,
	pub truth: &'step mut Truth<'run>,
	pub truth_map: &'step PlainMap,
	pub wanted: &'step TreeState,
}

impl Resolution<'_, '_> {
	fn asked_from_nothing(&mut self, name: &str, check: &PlainCheck) -> Attempt<PlainEnd> {
		if !self.is_fresh_made {
			self.truth.made_from_nothing(self.wanted)?;
			self.is_fresh_made = true;
		}
		self.truth.once_from_nothing(name, check)
	}

	fn forced_text(&self, name: Option<&str>) -> Attempt<String> {
		let forced = self.asker.forced(self.question, name)?;
		Ok(match (&forced.trouble, forced.passed) {
			(Some(trouble), _) => format!("with --force: {trouble}"),
			(None, true) => "with --force: OK".to_owned(),
			(None, false) => "with --force: KO".to_owned(),
		})
	}

	pub(crate) fn resolved(&mut self, difference: Difference) -> Attempt<Difference> {
		let is_open = matches!(
			difference.kind,
			DifferenceKind::FalseFail
				| DifferenceKind::FalseTest
				| DifferenceKind::MissedTest
				| DifferenceKind::WrongPass
		);
		if !is_open {
			return Ok(difference);
		}
		let Some(name) = difference.check.clone() else {
			let forced = self.forced_text(None)?;
			return Ok(told(difference, &forced));
		};
		let (Some(first), Some(check)) =
			(self.truth_map.get(&name), self.truth.plan.check.get(&name))
		else {
			return Ok(difference);
		};
		let second = self.truth.again(&name, check)?;
		let third = self.asked_from_nothing(&name, check)?;
		let judged = steady(difference, [first, &second, &third]);
		if judged.kind == DifferenceKind::StaleTruth {
			self.truth.is_stale = true;
		}
		if !judged.kind.is_about_check() {
			return Ok(judged);
		}
		let forced = self.forced_text(Some(&name))?;
		Ok(told(judged, &forced))
	}
}

fn other_kind(difference: Difference, kind: DifferenceKind, reason: &str) -> Difference {
	Difference {
		detail: format!(
			"{reason}; looked like {known}: {detail}",
			detail = difference.detail,
			known = difference.kind.text()
		),
		kind,
		..difference
	}
}

pub(crate) fn steady(difference: Difference, end_list: [&PlainEnd; 3]) -> Difference {
	let [first, second, third] = end_list;
	if let Some(reason) = end_list.iter().find_map(|end| match &end.verdict {
		PlainVerdict::Broken(reason) => Some(reason),
		PlainVerdict::Failed | PlainVerdict::Passed => None,
	}) {
		return other_kind(difference, DifferenceKind::BrokenTool, reason);
	}
	if first.verdict != second.verdict {
		return other_kind(
			difference,
			DifferenceKind::FlakyTruth,
			"the same command gave 2 verdicts",
		);
	}
	if first.verdict != third.verdict {
		return other_kind(
			difference,
			DifferenceKind::StaleTruth,
			"another verdict from nothing",
		);
	}
	let is_kept = |test: &String| {
		let named_count = end_list
			.iter()
			.filter(|end| end.failed.contains(test))
			.count();
		let wanted = if difference.kind == DifferenceKind::FalseTest {
			0
		} else {
			end_list.len()
		};
		named_count == wanted
	};
	let kept: Vec<String> = difference
		.test
		.iter()
		.filter(|test| is_kept(test))
		.cloned()
		.collect();
	if kept.is_empty() && !difference.test.is_empty() {
		return other_kind(
			difference,
			DifferenceKind::FlakyTruth,
			"not the same failing tests in 3 runs",
		);
	}
	Difference {
		test: kept,
		..difference
	}
}

fn told(difference: Difference, more: &str) -> Difference {
	Difference {
		detail: format!("{detail}; {more}", detail = difference.detail),
		..difference
	}
}
