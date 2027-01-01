use std::collections::BTreeSet;

use crate::answer::{Answer, AnsweredCheck, Status};
use crate::plain_verdict::PlainVerdict;
use crate::record::StepRecord;
use crate::step::Disturbance;

#[derive(Clone, Copy, Debug, Default)]
struct HitTotal {
	all: usize,
	hit: usize,
}

fn answer_list(record_list: &[StepRecord]) -> impl Iterator<Item = &Answer> {
	record_list
		.iter()
		.filter(|record| record.step.number > 0)
		.flat_map(|record| record.disturbed.iter().chain([&record.answer]))
}

fn hit_total<F>(record_list: &[StepRecord], is_wanted: F) -> HitTotal
where
	F: Fn(&Disturbance) -> bool,
{
	record_list
		.iter()
		.filter(|record| is_wanted(&record.step.disturbance))
		.filter_map(|record| record.is_hit)
		.fold(HitTotal::default(), |total, is_hit| HitTotal {
			all: total.all.saturating_add(1),
			hit: total.hit.saturating_add(usize::from(is_hit)),
		})
}

pub(crate) fn hit_line(record_list: &[StepRecord]) -> String {
	let signal = hit_total(record_list, |known| matches!(known, Disturbance::Stop(_)));
	let edit = hit_total(record_list, |known| matches!(known, Disturbance::Edit(_)));
	if signal.all == 0 && edit.all == 0 {
		return String::new();
	}
	format!(
		"a running `check` was hit by {signal_hit} of {signal_all} signals and {edit_hit} of {edit_all} edits\n",
		edit_all = edit.all,
		edit_hit = edit.hit,
		signal_all = signal.all,
		signal_hit = signal.hit
	)
}

pub(crate) fn log_only_line(record_list: &[StepRecord]) -> String {
	let is_told = |check: &AnsweredCheck| !check.failed.is_empty();
	let count = |is_counted: fn(&AnsweredCheck) -> bool| {
		answer_list(record_list)
			.flat_map(|answer| &answer.check)
			.filter(|check| is_told(check) && is_counted(check))
			.count()
	};
	let only = count(|check| !check.log_only.is_empty());
	if only == 0 {
		return String::new();
	}
	format!(
		"a failing test stood in the log and in no `finding`: {only} of {all} answers with a failing test\n",
		all = count(|_| true)
	)
}

pub(crate) fn name_line<'name, L>(head: &str, name_list: L) -> String
where
	L: Iterator<Item = &'name String>,
{
	let name_set: BTreeSet<&str> = name_list.map(String::as_str).collect();
	if name_set.is_empty() {
		return String::new();
	}
	format!(
		"{head}: {name}\n",
		name = name_set.into_iter().collect::<Vec<_>>().join(", ")
	)
}

pub(crate) fn stored_line(record_list: &[StepRecord]) -> String {
	let count = |status| {
		answer_list(record_list)
			.flat_map(|answer| &answer.check)
			.filter(|check| check.cached && check.status == status)
			.count()
	};
	format!(
		"answered from the store: {passed} OK, {failed} KO\n",
		failed = count(Status::Failed),
		passed = count(Status::Passed)
	)
}

pub(crate) fn turn_line(record_list: &[StepRecord]) -> String {
	let red_list: Vec<bool> = record_list
		.iter()
		.filter(|record| !record.step.question.is_of_index())
		.map(|record| {
			record
				.truth
				.values()
				.any(|end| end.verdict == PlainVerdict::Failed)
		})
		.collect();
	let next_list = red_list.iter().zip(red_list.iter().skip(1));
	let from_green = next_list.clone().filter(|(before, _)| !**before).count();
	let turned = next_list
		.filter(|(before, after)| !**before && **after)
		.count();
	format!(
		"from green to red: {turned} of {from_green} steps that started green, only there a stored OK can be wrong\n"
	)
}
