use plan::{Block, PlanState, PlannedCheck, ReadyCheck, Reason, SkipReason};
use setting::UnitRule;

use crate::absent_tool::absent_tool_text;
use crate::disabled_row::DISABLED;
use crate::opened::Opened;
use crate::run_hint::RunHint;
use crate::shell_row::shell_error;

const TOLD_SKIP_LIST: [(SkipReason, &str); 5] = [
	(SkipReason::NoFile, "no file"),
	(SkipReason::Offline, "offline"),
	(SkipReason::Skipped, "skipped"),
	(SkipReason::Untouched, "untouched"),
	(SkipReason::WithoutNix, "nix not found:"),
];

pub(crate) fn plan_text(hint: RunHint<'_>, warning_list: &[String]) -> String {
	let opened = hint.opened;
	let mut line_list: Vec<String> = warning_list
		.iter()
		.map(|warning| format!("warning: {warning}"))
		.collect();
	if let Some(error) = shell_error(&opened.workspace) {
		line_list.push(format!("shell {message}", message = error.message));
	}
	line_list.extend(
		opened
			.check_list
			.iter()
			.filter_map(|planned| planned_line(planned)),
	);
	if opened.scope.is_empty() {
		line_list.push(format!(
			"no file touched, {command} judges everything",
			command = hint.full().join(" ")
		));
	}
	let rest = rest_line(opened, &hint.manual_list());
	if !rest.is_empty() {
		line_list.push(rest);
	}
	if let Some(text) = absent_tool_text(opened) {
		line_list.push(format!("warning: {text}"));
	}
	if line_list.is_empty() {
		line_list.push("no check".to_owned());
	}
	line_list.push(String::new());
	line_list.join("\n")
}

fn blocked_text(block: &Block) -> String {
	match block {
		Block::MissingFile(path) => format!("cannot run: {path} does not exist"),
		Block::MissingProgram(program_list) => format!(
			"cannot run: {name_list} not found",
			name_list = program_list.join(", ")
		),
		Block::Shell => "after shell".to_owned(),
	}
}

const fn is_stored(planned: &PlannedCheck) -> bool {
	matches!(&planned.state, PlanState::Ready(ready) if ready.run_list.is_empty() && ready.failed_list.is_empty())
}

fn planned_line(planned: &PlannedCheck) -> Option<String> {
	let name = &planned.check.name;
	match &planned.state {
		PlanState::Blocked(block) => Some(format!("{name} {text}", text = blocked_text(block))),
		PlanState::Ready(ready) if ready.run_list.is_empty() => {
			(!ready.failed_list.is_empty()).then(|| format!("{name} failed before, stored"))
		}
		PlanState::Ready(ready) => Some(ready_line(planned, ready)),
		PlanState::Skipped(_) => None,
	}
}

fn ready_line(planned: &PlannedCheck, ready: &ReadyCheck) -> String {
	let name = &planned.check.name;
	let reason = ready
		.reason
		.as_ref()
		.map_or_else(|| "new".to_owned(), ToString::to_string);
	let help = ready
		.reason
		.as_ref()
		.and_then(Reason::way_out)
		.map_or_default(|text| format!("\nhelp: {text}"));
	if planned.check.unit == UnitRule::File {
		let count = ready.run_list.len();
		let word = if count == 1 { "file" } else { "files" };
		format!("{name} {count} {word}, {reason}")
	} else {
		format!("{name} {reason}{help}")
	}
}

fn rest_line(opened: &Opened, manual_list: &[&str]) -> String {
	let stored = opened
		.check_list
		.iter()
		.filter(|planned| is_stored(planned))
		.count();
	let skipped = TOLD_SKIP_LIST.into_iter().filter_map(|(wanted, word)| {
		let name_list: Vec<&str> = opened
			.check_list
			.iter()
			.filter(
				|planned| matches!(planned.state, PlanState::Skipped(reason) if reason == wanted),
			)
			.map(|planned| planned.check.name.as_str())
			.collect();
		let is_named = matches!(
			wanted,
			SkipReason::Offline | SkipReason::Skipped | SkipReason::WithoutNix
		);
		(!name_list.is_empty()).then(|| {
			if is_named {
				format!("{word} {names}", names = name_list.join(" "))
			} else {
				format!("{word} {count}", count = name_list.len())
			}
		})
	});
	(stored > 0)
		.then(|| format!("stored {stored}"))
		.into_iter()
		.chain(skipped)
		.chain(
			(!opened.disabled_list.is_empty())
				.then(|| format!("{DISABLED} {names}", names = opened.disabled_list.join(" "))),
		)
		.chain(
			(!manual_list.is_empty())
				.then(|| format!("manual {names}", names = manual_list.join(" "))),
		)
		.collect::<Vec<_>>()
		.join(", ")
}
