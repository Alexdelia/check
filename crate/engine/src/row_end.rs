use finding::bare_message;
use finding::{Finding, Parser};
use plan::{PlanState, PlannedCheck, Reason, Scope, SkipReason};
use proc::ReportRowHandle;
use setting::Kind;
use ui::{Fragment, Notice, ReportDetailBlock, ReportOutcome, prose};
use verdict::Breakage;

use crate::check_end::{CheckEnd, Origin, Verdict, Warning};
use crate::cut_line::cut_line;
use crate::finding_notice::finding_head;
use crate::finding_view::{DetailRule, FindingView};
use crate::message::message;
use crate::process_hint::process_hint;
use crate::ref_name::RefName;
use crate::run_hint::{RunHint, hinted};
use crate::unmatched_pattern::is_pattern_unmatched;

const NOT_STORED: &str = "result not stored";
const DETAILED_TEST_COUNT: usize = 5;
const TAIL_LINE_COUNT: usize = 20;

pub(crate) struct RowTeller<'run> {
	pub hint: RunHint<'run>,
	pub ref_name: RefName<'run>,
	pub view: FindingView,
}

impl<'run> RowTeller<'run> {
	pub(crate) fn is_touched(&self, finding: &Finding) -> bool {
		is_touched(&self.hint.opened.scope, finding)
	}

	pub(crate) fn new(hint: RunHint<'run>, ref_name: RefName<'run>) -> Self {
		Self {
			hint,
			ref_name,
			view: FindingView::default(),
		}
	}

	pub(crate) fn tell(&self, row: ReportRowHandle<'_>, planned: &PlannedCheck, end: &CheckEnd) {
		let name = &planned.check.name;
		if end.is_failure() {
			self.tell_failure(&row, planned, end);
		}
		for warning in &end.warning_list {
			row.warn(warning_notice(name, end, warning));
		}
		if let Some(note) = &end.note {
			row.info(vec![message(note)]);
		}
		if let Some(reason) = reason_text(planned, end) {
			row.info(vec![message(&reason)]);
		}
		if end.shows_stored || (end.origin == Origin::Stored && end.is_failure()) {
			row.warn(Notice {
				help: Some(prose!(
					"nothing it reads changed: {} runs it again",
					hinted(&self.hint.force(name))
				)),
				prose: prose!("stored result"),
			});
		}
		if let Some(text) = process_hint(planned, end) {
			row.warn(Notice {
				help: Some(prose!("{}", message(&text))),
				prose: prose!("{} starts 1 process per file", message(name)),
			});
		}
		if let Some(whole) = self.ref_name.whole().filter(|_| end.is_failure()) {
			row.warn(prose!("{}", message(&whole)));
		}
		if let Some(path) = end.log.as_ref().filter(|_| end.is_failure()) {
			row.log_pointer(path);
		}
		row.finished(outcome(end), end.duration);
	}

	fn tell_failure(&self, row: &ReportRowHandle<'_>, planned: &PlannedCheck, end: &CheckEnd) {
		self.tell_finding_list(row, planned, end);
		if let Verdict::Broken(breakage) = &end.verdict {
			tell_broken(row, breakage, &end.text);
		}
		if is_pattern_unmatched(planned, end) {
			row.warn(prose!("the pattern of 'parser' matches no line"));
		}
		for variable in &end.withheld_list {
			row.warn(Notice {
				help: Some(prose!(
					"{}",
					message(&format!(
						"[check.{name}] pass_env = [\"{variable}\"]",
						name = planned.check.name
					))
				)),
				prose: prose!("{} is set in your shell but not passed", message(variable)),
			});
		}
	}

	fn tell_finding_list(&self, row: &ReportRowHandle<'_>, planned: &PlannedCheck, end: &CheckEnd) {
		let hint = planned.check.hint.as_deref();
		let raw = unread_finding(planned, end);
		let told_list: Vec<&Finding> = end
			.finding_list
			.iter()
			.filter(|finding| raw.is_none() || finding.is_guess)
			.collect();
		if raw.is_none() || !told_list.is_empty() {
			self.view.tell(
				row,
				&planned.check.name,
				&told_list,
				DetailRule {
					hint: hint.filter(|_| raw.is_none()),
					limit: if matches!(planned.check.kind, Kind::Test(_)) {
						DETAILED_TEST_COUNT
					} else {
						usize::MAX
					},
				},
				&|finding| self.is_touched(finding),
			);
		}
		if let Some(finding) = raw {
			let is_told = |line: &str| {
				line == finding.message
					|| told_list
						.iter()
						.any(|known| !known.message.is_empty() && line.contains(&known.message))
			};
			let text = without_line(&end.text, is_told);
			tell_tail(row, finding_head(finding), &text, hint);
		}
		if let Some(text) = end.left_out.message() {
			row.warn(prose!("{}", message(&text)));
		}
	}
}

fn is_tool_line(line: &str) -> bool {
	!line.trim().is_empty() && !line.starts_with("$ ") && !line.starts_with("exit code ")
}

pub(crate) fn is_touched(scope: &Scope, finding: &Finding) -> bool {
	scope.whole.is_some()
		|| finding
			.path
			.as_ref()
			.is_none_or(|path| scope.touched_set.contains(path))
}

const fn outcome(end: &CheckEnd) -> ReportOutcome {
	match (&end.verdict, end.origin) {
		(Verdict::Broken(_) | Verdict::Failed, _) => ReportOutcome::Failed,
		(Verdict::Cut, _) => ReportOutcome::Waiting,
		(Verdict::NotRun(_) | Verdict::Skipped(_), _) => ReportOutcome::Skipped,
		(Verdict::Passed, Origin::Run) => ReportOutcome::Passed,
		(Verdict::Passed, Origin::Shared | Origin::Stored) => ReportOutcome::Cached,
	}
}

fn tells_what_was_not_stored(end: &CheckEnd) -> bool {
	end.note
		.iter()
		.chain(end.warning_list.iter().map(|warning| &warning.message))
		.any(|text| text.ends_with(NOT_STORED))
}

fn reason_text(planned: &PlannedCheck, end: &CheckEnd) -> Option<String> {
	match &end.verdict {
		Verdict::Cut => None,
		Verdict::NotRun(reason) => Some(reason.clone()),
		Verdict::Skipped(reason) => Some(skip_text(*reason).to_owned()),
		Verdict::Broken(_) | Verdict::Failed | Verdict::Passed => match &planned.state {
			PlanState::Ready(ready) => ready
				.reason
				.as_ref()
				.filter(|reason| {
					!matches!(reason, Reason::Unstored(_)) || !tells_what_was_not_stored(end)
				})
				.map(ToString::to_string),
			PlanState::Blocked(_) | PlanState::Skipped(_) => None,
		},
	}
}

pub(crate) const fn skip_text(reason: SkipReason) -> &'static str {
	match reason {
		SkipReason::NoFile => "no file",
		SkipReason::Offline => "offline",
		SkipReason::Skipped => "skipped",
		SkipReason::Untouched => "untouched",
		SkipReason::WithoutNix => "nix not found",
	}
}

fn tell_broken(row: &ReportRowHandle<'_>, breakage: &Breakage, text: &str) {
	let head = message(&cut_line(&breakage.message));
	if let Some(help) = &breakage.help {
		row.error(Notice {
			help: Some(prose!("{}", message(help))),
			prose: prose!("{}", head),
		});
	} else {
		let rest = without_line(text, |line| breakage.message.ends_with(line));
		tell_tail(row, head, &rest, None);
	}
}

pub(crate) fn tell_tail(row: &ReportRowHandle<'_>, head: Fragment, text: &str, hint: Option<&str>) {
	let line_list: Vec<&str> = text
		.lines()
		.filter(|line| !line.trim().is_empty())
		.collect();
	let first = line_list.len().saturating_sub(TAIL_LINE_COUNT);
	let tail = line_list.get(first..).unwrap_or_default();
	if tail.is_empty() {
		row.error(Notice {
			help: hint.map(|known| prose!("{}", message(known))),
			prose: prose!("{}", head),
		});
		return;
	}
	row.detail(ReportDetailBlock::new(
		head,
		None,
		tail.iter()
			.map(|line| cut_line(line))
			.chain(hint.map(|known| format!("help: {known}")))
			.map(|line| vec![message(&line)])
			.collect(),
	));
}

fn unread_finding<'end>(planned: &PlannedCheck, end: &'end CheckEnd) -> Option<&'end Finding> {
	let is_raw = matches!(&planned.check.kind, Kind::Command(command) if matches!(command.parser, Parser::Guess | Parser::Raw));
	let line_count = end.text.lines().filter(|line| is_tool_line(line)).count();
	let mut own_iter = end.finding_list.iter().filter(|finding| !finding.is_guess);
	let finding = own_iter.next()?;
	let has_guess = end.finding_list.iter().any(|known| known.is_guess);
	let is_shown = is_raw && line_count > 1 && end.verdict == Verdict::Failed;
	(is_shown && (has_guess || own_iter.next().is_none())).then_some(finding)
}

pub(crate) fn without_line(text: &str, is_told: impl Fn(&str) -> bool) -> String {
	text.lines()
		.filter(|line| line.trim().is_empty() || !is_told(bare_message(line)))
		.collect::<Vec<_>>()
		.join("\n")
}

fn warning_notice(name: &str, end: &CheckEnd, warning: &Warning) -> Notice {
	let text = if end.is_failure() {
		warning.message.clone()
	} else {
		warning.named(name)
	};
	Notice {
		help: warning
			.help
			.as_ref()
			.map(|help| prose!("{}", message(help))),
		prose: prose!("{}", message(&text)),
	}
}
