use std::collections::BTreeSet;

use crate::answer::{Answer, AnsweredCheck, NameSource};
use crate::asker::Asker;
use crate::damage::shown;
use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;
use crate::plan::PlainCheck;
use crate::steady::{judged_beside, steady};
use crate::step::Question;
use crate::tree_state::TreeState;
use crate::trouble::Attempt;
use crate::truth::{PlainEnd, PlainMap, Truth};
use crate::watch::Watch;

const MORE_COUNT: usize = 8;

pub(crate) struct Resolution<'step, 'run> {
	pub asker: Asker<'run>,
	pub flaky_set: &'step mut BTreeSet<String>,
	pub is_fresh_made: bool,
	pub is_from_nothing: bool,
	pub question: Question,
	pub truth: &'step mut Truth<'run>,
	pub truth_map: &'step PlainMap,
	pub unsteady_set: &'step mut BTreeSet<String>,
	pub wanted: &'step TreeState,
}

struct Watched {
	answer: Answer,
	found: Vec<Difference>,
}

impl Resolution<'_, '_> {
	fn again(&self, name: &str, check: &PlainCheck) -> Attempt<PlainEnd> {
		if self.is_from_nothing {
			self.truth.once_from_nothing(name, check)
		} else {
			self.truth.again(name, check)
		}
	}

	fn asked_from_nothing(&mut self, name: &str, check: &PlainCheck) -> Attempt<PlainEnd> {
		if !self.is_fresh_made {
			self.truth.made_from_nothing(self.wanted)?;
			self.is_fresh_made = true;
		}
		self.truth.once_from_nothing(name, check)
	}

	fn compared(
		&mut self,
		difference: Difference,
		first: &PlainEnd,
		name: &str,
		check: &PlainCheck,
	) -> Attempt<Difference> {
		let mut same_list = vec![first.clone(), self.again(name, check)?];
		let third = self.asked_from_nothing(name, check)?;
		let fresh = (!self.is_from_nothing).then_some(&third);
		self.note_unsteady(&same_list.iter().chain([&third]));
		if self.is_from_nothing {
			same_list.push(third.clone());
		}
		let is_doubted = difference
			.test
			.iter()
			.any(|test| self.unsteady_set.contains(test));
		if is_doubted {
			for _ in 0..MORE_COUNT {
				same_list.push(self.again(name, check)?);
			}
			self.note_unsteady(&same_list.iter());
		}
		Ok(judged_beside(
			steady(difference, &same_list, fresh),
			self.flaky_set,
		))
	}

	fn note_unsteady<'end, L>(&mut self, end_list: &L)
	where
		L: Iterator<Item = &'end PlainEnd> + Clone,
	{
		let is_everywhere = |test: &String| end_list.clone().all(|end| end.failed.contains(test));
		let changing: Vec<String> = end_list
			.clone()
			.flat_map(|end| &end.failed)
			.filter(|test| !is_everywhere(test))
			.cloned()
			.collect();
		self.flaky_set.extend(changing.iter().cloned());
		self.unsteady_set.extend(changing);
	}

	pub(crate) fn resolved(&mut self, difference: Difference) -> Attempt<Vec<Difference>> {
		match difference.kind {
			DifferenceKind::FalseFail
			| DifferenceKind::FalseTest
			| DifferenceKind::MissedTest
			| DifferenceKind::WrongPass => self.tried(difference),
			DifferenceKind::NoRoom => self.with_room(difference),
			DifferenceKind::BrokenTool
			| DifferenceKind::ChangedDuring
			| DifferenceKind::Contradiction
			| DifferenceKind::Damage
			| DifferenceKind::FlakyTruth
			| DifferenceKind::NoAnswer
			| DifferenceKind::NoPlain
			| DifferenceKind::NoVerdict
			| DifferenceKind::RedBase
			| DifferenceKind::StaleTruth
			| DifferenceKind::Unsteady => Ok(vec![difference]),
		}
	}

	fn tried(&mut self, difference: Difference) -> Attempt<Vec<Difference>> {
		let judged = match difference.check.clone() {
			None => difference,
			Some(name) => {
				let plan = self.truth.plan;
				let (Some(first), Some(check)) = (self.truth_map.get(&name), plan.check.get(&name))
				else {
					return Ok(vec![difference]);
				};
				self.compared(difference, first, &name, check)?
			}
		};
		if judged.kind == DifferenceKind::StaleTruth {
			self.truth.is_stale = true;
		}
		if !judged.kind.is_about_check() {
			return Ok(vec![judged]);
		}
		let name = judged.check.clone();
		let Watched { answer, found } = self.watched("with --force", |asker, question| {
			asker.forced(question, name.as_deref())
		})?;
		let (kept, gone) = unblamed(judged, &answer);
		self.unsteady_set.extend(gone);
		Ok([vec![told(kept, &forced_text(&answer))], found].concat())
	}

	fn watched<F>(&self, label: &str, ask: F) -> Attempt<Watched>
	where
		F: FnOnce(Asker<'_>, Question) -> Attempt<Answer>,
	{
		let mut watch = Watch::start(self.asker.git, self.asker.plan)?;
		let answer = ask(self.asker, self.question)?;
		let damage = watch.damage()?;
		let of_damage = (!damage.is_empty()).then(|| {
			Difference::new(
				DifferenceKind::Damage,
				None,
				format!("{label}: {text}", text = shown(&damage)),
			)
		});
		let of_trouble = answer.trouble.as_ref().map(|trouble| {
			Difference::new(
				DifferenceKind::NoAnswer,
				None,
				format!("{label}: {trouble}"),
			)
		});
		Ok(Watched {
			found: of_damage.into_iter().chain(of_trouble).collect(),
			answer,
		})
	}

	fn with_room(&mut self, difference: Difference) -> Attempt<Vec<Difference>> {
		let Watched { answer, found } = self.watched("asked again", |asker, question| {
			asker.uncounted_answer(question)
		})?;
		let is_red = answered(&answer, difference.check.as_deref())
			.map_or(!answer.passed, AnsweredCheck::is_red);
		let judged = if is_red {
			self.tried(Difference {
				detail: format!("KO twice, {reason}", reason = difference.detail),
				kind: DifferenceKind::FalseFail,
				..difference
			})?
		} else {
			vec![told(difference, "OK when asked again")]
		};
		Ok([judged, found].concat())
	}
}

fn answered<'answer>(
	answer: &'answer Answer,
	name: Option<&str>,
) -> Option<&'answer AnsweredCheck> {
	answer
		.check
		.iter()
		.find(|check| Some(check.name.as_str()) == name)
}

fn forced_text(forced: &Answer) -> String {
	if let Some(trouble) = &forced.trouble {
		return format!("with --force: {trouble}");
	}
	if forced.passed {
		return "with --force: OK".to_owned();
	}
	let failed: Vec<&str> = forced
		.check
		.iter()
		.flat_map(|check| &check.failed)
		.map(String::as_str)
		.collect();
	if failed.is_empty() {
		"with --force: KO".to_owned()
	} else {
		format!("with --force: KO, {test}", test = failed.join(", "))
	}
}

fn told(difference: Difference, more: &str) -> Difference {
	Difference {
		detail: format!("{detail}; {more}", detail = difference.detail),
		..difference
	}
}

pub(crate) fn unblamed(difference: Difference, forced: &Answer) -> (Difference, Vec<String>) {
	let is_blame = matches!(
		difference.kind,
		DifferenceKind::FalseFail | DifferenceKind::FalseTest
	);
	let found = answered(forced, difference.check.as_deref());
	let Some(check) = found.filter(|check| is_blame && !difference.is_stored && !check.cached)
	else {
		return (difference, Vec::new());
	};
	let (kept, gone): (Vec<String>, Vec<String>) = difference
		.test
		.iter()
		.cloned()
		.partition(|test| check.named_count(test, NameSource::FindingOrLog) > 0);
	if gone.is_empty() {
		return (difference, gone);
	}
	if kept.is_empty() {
		let known = difference.kind.text();
		let judged = Difference {
			detail: format!(
				"`check` ran it twice and it failed once; looked like {known}: {detail}",
				detail = difference.detail
			),
			kind: DifferenceKind::Unsteady,
			..difference
		};
		return (judged, gone);
	}
	(
		Difference {
			test: kept,
			..difference
		},
		gone,
	)
}
