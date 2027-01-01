use std::collections::BTreeMap;

use crate::answer::Answer;
use crate::record::StepRecord;
use crate::step::{Disturbance, StepKind};

const ASKED_AGAIN: &str = "asked again";
const AT_ONCE: &str = "several at once";
const OTHER: &str = "all other";
const UNDONE: &str = "undo";

#[derive(Clone, Copy, Debug, Default)]
struct StartTotal {
	question: u64,
	start: u64,
	with_start: u64,
}

pub(crate) fn start_table(record_list: &[StepRecord]) -> String {
	let mut total_map: BTreeMap<&str, StartTotal> = BTreeMap::new();
	for record in record_list {
		if record.step.number == 0 {
			continue;
		}
		let (situation, count) = started(record);
		let total = total_map.entry(situation).or_default();
		total.question = total.question.saturating_add(1);
		total.start = total.start.saturating_add(count);
		total.with_start = total.with_start.saturating_add(u64::from(count > 0));
	}
	if total_map.values().all(|total| total.start == 0) {
		return String::new();
	}
	let body = total_map
		.iter()
		.map(|(situation, total)| {
			format!(
				"| {situation} | {question} | {with_start} | {start} |\n",
				question = total.question,
				start = total.start,
				with_start = total.with_start
			)
		})
		.collect::<Vec<_>>()
		.concat();
	format!(
		"| situation | questions | with a start | programs started |\n|---|---|---|---|\n{body}"
	)
}

fn answer_start(answer: &Answer) -> u64 {
	answer
		.start_map
		.values()
		.copied()
		.fold(0, u64::saturating_add)
}

fn started(record: &StepRecord) -> (&'static str, u64) {
	let own = answer_start(&record.answer);
	match (&record.step.disturbance, record.step.kind) {
		(Disturbance::Again, _) => (ASKED_AGAIN, own),
		(Disturbance::Beside(_), _) => (
			AT_ONCE,
			record
				.disturbed
				.iter()
				.map(answer_start)
				.fold(0, u64::saturating_add),
		),
		(Disturbance::Nothing, StepKind::Undo(_) | StepKind::UndoAll) => (UNDONE, own),
		(Disturbance::Edit(_) | Disturbance::Nothing | Disturbance::Stop(_), _) => (OTHER, own),
	}
}
