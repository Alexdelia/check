use crate::difference::Difference;
use crate::record::StepRecord;

pub(crate) fn step_line(record: &StepRecord) -> String {
	let step = &record.step;
	let verdict = if record.answer.passed { "OK" } else { "KO" };
	let found = record
		.difference
		.iter()
		.map(difference_text)
		.collect::<Vec<_>>()
		.join(" | ");
	format!(
		"{number} {kind}: {what} | {question}{disturbance} {verdict} {wall_ms} ms{gap}{found}\n",
		disturbance = disturbance_text(record),
		gap = if found.is_empty() { "" } else { " | " },
		kind = step.kind.text(),
		number = step.number,
		question = step.question.text(),
		wall_ms = record.answer.wall_ms,
		what = step.what
	)
}

pub(crate) fn difference_text(found: &Difference) -> String {
	let place = [found.check.clone(), Some(found.test.join(", "))]
		.into_iter()
		.flatten()
		.filter(|text| !text.is_empty())
		.collect::<Vec<_>>()
		.join(" ");
	format!(
		"{kind}: {place}{gap}({detail})",
		detail = found.detail.replace('\n', " "),
		gap = if place.is_empty() { "" } else { " " },
		kind = found.kind.text()
	)
}

pub(crate) fn disturbance_text(record: &StepRecord) -> String {
	let late = if record.is_hit == Some(false) {
		" (too late, it had ended)"
	} else {
		""
	};
	record
		.step
		.disturbance
		.text()
		.map_or_else(String::new, |text| format!(", {text}{late}"))
}
