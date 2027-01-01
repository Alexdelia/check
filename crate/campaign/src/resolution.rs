use std::collections::BTreeSet;
use std::iter;

use crate::answer::{Answer, AnsweredCheck};
use crate::asker::Asker;
use crate::damage::shown;
use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;
use crate::joint_difference::is_told_as;
use crate::plan::PlainCheck;
use crate::random_blame::{answered, excused, is_fresh_blame, unrepeated};
use crate::steady::{changing_set, is_stored_blame, judged_beside, steady};
use crate::step::Question;
use crate::tree_state::TreeState;
use crate::trouble::Attempt;
use crate::truth::{PlainEnd, PlainMap, Truth};
use crate::watch::Watch;

const FORCED_COUNT: usize = 5;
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Turn {
	First,
	Second,
}

struct Plain<'step, 'run> {
	check: &'run PlainCheck,
	first: &'step PlainEnd,
	name: &'run str,
}

struct Watched {
	answer: Answer,
	found: Vec<Difference>,
}

impl<'step, 'run> Resolution<'step, 'run> {
	fn again(&self, plain: &Plain<'_, '_>) -> Attempt<PlainEnd> {
		if self.is_from_nothing {
			self.truth.once_from_nothing(plain.name, plain.check)
		} else {
			self.truth.again(plain.name, plain.check)
		}
	}

	fn asked_from_nothing(&mut self, plain: &Plain<'_, '_>) -> Attempt<PlainEnd> {
		if !self.is_fresh_made {
			self.truth.made_from_nothing(self.wanted)?;
			self.is_fresh_made = true;
		}
		self.truth.once_from_nothing(plain.name, plain.check)
	}

	fn compared(&mut self, difference: Difference, plain: &Plain<'_, '_>) -> Attempt<Difference> {
		let mut same_list = vec![plain.first.clone(), self.again(plain)?];
		let from_nothing = self.asked_from_nothing(plain)?;
		let fresh = if self.is_from_nothing {
			same_list.push(from_nothing);
			None
		} else {
			Some(from_nothing)
		};
		self.note_flaky(&same_list);
		let is_doubted = is_stored_blame(&difference)
			|| difference
				.test
				.iter()
				.any(|test| self.unsteady_set.contains(test));
		if is_doubted {
			same_list.extend(self.more_end_list(plain)?);
			self.note_flaky(&same_list);
		}
		Ok(judged_beside(
			steady(difference, &same_list, fresh.as_ref()),
			self.flaky_set,
		))
	}

	fn doubted(&mut self, blamed: &Difference, gone: &[String]) -> Attempt<()> {
		if gone.iter().all(|test| self.unsteady_set.contains(test)) {
			return Ok(());
		}
		if let Some(plain) = self.plain(blamed) {
			let mut same_list = vec![plain.first.clone()];
			same_list.extend(self.more_end_list(&plain)?);
			self.note_flaky(&same_list);
			self.unsteady_set.extend(gone.iter().cloned());
		}
		Ok(())
	}

	fn forced(&mut self, judged: Difference, turn: Turn) -> Attempt<Vec<Difference>> {
		let name = judged.check.clone();
		let mut blamed = judged;
		let mut found_list = Vec::new();
		let mut text = String::new();
		for _ in 0..FORCED_COUNT {
			let Watched { answer, found } = self.watched("with --force", |asker, question| {
				asker.forced(question, name.as_deref())
			})?;
			found_list.extend(found);
			let gone = unrepeated(&blamed, &answer);
			text = forced_text(&answer, !gone.is_empty());
			if turn == Turn::Second {
				break;
			}
			self.doubted(&blamed, &gone)?;
			blamed = excused(blamed, &gone, self.flaky_set);
			if !self.is_random_blame(&blamed) {
				break;
			}
		}
		Ok([vec![told(blamed, &text)], found_list].concat())
	}

	fn is_random_blame(&self, difference: &Difference) -> bool {
		is_fresh_blame(difference)
			&& difference
				.test
				.iter()
				.any(|test| self.flaky_set.contains(test))
	}

	fn more_end_list(&self, plain: &Plain<'_, '_>) -> Attempt<Vec<PlainEnd>> {
		iter::repeat_with(|| self.again(plain))
			.take(MORE_COUNT)
			.collect()
	}

	fn note_flaky(&mut self, same_list: &[PlainEnd]) {
		let changing = changing_set(same_list);
		self.flaky_set.extend(changing.iter().cloned());
		self.unsteady_set.extend(changing);
	}

	fn plain(&self, difference: &Difference) -> Option<Plain<'step, 'run>> {
		let plan = self.truth.plan;
		let (name, check) = plan.check.get_key_value(difference.check.as_ref()?)?;
		Some(Plain {
			check,
			first: self.truth_map.get(name)?,
			name,
		})
	}

	fn refused(&self, difference: Difference) -> Attempt<Vec<Difference>> {
		let Watched { answer, found } = self.watched("with --force", |asker, question| {
			asker.forced(question, None)
		})?;
		let is_repeated = answer
			.refusal
			.as_ref()
			.is_some_and(|reason| is_told_as(&difference.detail, reason));
		let judged = if is_repeated {
			told(difference, "the same with --force")
		} else {
			let wrong = Difference {
				kind: DifferenceKind::FalseFail,
				..difference
			};
			told(wrong, &refusal_text(&answer))
		};
		Ok([vec![judged], found].concat())
	}

	pub(crate) fn resolved(&mut self, difference: Difference) -> Attempt<Vec<Difference>> {
		match difference.kind {
			DifferenceKind::EndlessPass
			| DifferenceKind::FalseFail
			| DifferenceKind::FalseTest
			| DifferenceKind::MissedTest
			| DifferenceKind::WrongPass => self.tried(difference, Turn::First),
			DifferenceKind::NoRoom => self.with_room(difference),
			DifferenceKind::Refused => self.refused(difference),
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

	fn tried(&mut self, difference: Difference, turn: Turn) -> Attempt<Vec<Difference>> {
		let judged = if difference.check.is_none() {
			difference
		} else if let Some(plain) = self.plain(&difference) {
			self.compared(difference, &plain)?
		} else {
			return Ok(vec![difference]);
		};
		if judged.kind == DifferenceKind::StaleTruth {
			self.truth.is_stale = true;
		}
		if !judged.kind.is_about_check() {
			return Ok(vec![judged]);
		}
		self.forced(judged, turn)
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
			let again = Difference {
				detail: format!("KO twice, {reason}", reason = difference.detail),
				kind: DifferenceKind::FalseFail,
				..difference
			};
			self.tried(again, Turn::Second)?
		} else {
			vec![told(difference, "OK when asked again")]
		};
		Ok([judged, found].concat())
	}
}

fn forced_text(forced: &Answer, is_unrepeated: bool) -> String {
	let head = if is_unrepeated {
		"not repeated by --force"
	} else {
		"with --force"
	};
	if let Some(trouble) = &forced.trouble {
		return format!("{head}: {trouble}");
	}
	if forced.passed {
		return format!("{head}: OK");
	}
	let failed: Vec<&str> = forced
		.check
		.iter()
		.flat_map(|check| &check.failed)
		.map(String::as_str)
		.collect();
	if failed.is_empty() {
		format!("{head}: KO")
	} else {
		format!("{head}: KO, {test}", test = failed.join(", "))
	}
}

fn refusal_text(forced: &Answer) -> String {
	forced.refusal.as_ref().map_or_else(
		|| forced_text(forced, false),
		|reason| format!("with --force: {reason}"),
	)
}

fn told(difference: Difference, more: &str) -> Difference {
	Difference {
		detail: format!("{detail}; {more}", detail = difference.detail),
		..difference
	}
}
