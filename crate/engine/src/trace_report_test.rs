use std::time::Duration;

use trace::{Changed, Reason, Report};

use crate::ruling::Outcome;
use crate::trace_report::{ChangeKind, Seen, TraceReport, TraceRetry};

const SECOND: Duration = Duration::from_secs(1);

fn called(call_count: u64, changed_list: Vec<Changed>, was_cut: bool) -> TraceReport {
	let mut known = TraceReport::default();
	known.add(
		Report {
			after_mark: None,
			call_count,
			changed_list,
			ended_list: Vec::new(),
			not_started: None,
			part_list: Vec::new(),
			trace: Ok(()),
		},
		was_cut,
	);
	known
}

fn report(changed_list: Vec<Changed>) -> TraceReport {
	called(0, changed_list, false)
}

fn ring() -> Changed {
	Changed::AsyncRing("/bin/node".into())
}

const fn seen(outcome: Outcome) -> Seen {
	Seen {
		is_over_limit: false,
		is_signal_known: false,
		outcome,
		spent: SECOND,
	}
}

#[test]
fn result_that_the_tracer_changed_is_asked_again_without_it() {
	for changed in [
		Changed::AnyPrivilege,
		Changed::Listener,
		Changed::Privilege("/bin/sudo".into()),
		Changed::Strict,
		Changed::Tracer,
	] {
		let known = report(vec![changed.clone()]);
		for outcome in [Outcome::Broken, Outcome::Failed, Outcome::Passed] {
			let end = seen(outcome);
			assert_eq!(
				known.retry(&end),
				Some(TraceRetry::Untraced),
				"{changed:?} {outcome:?}"
			);
			assert_eq!(known.kind(&end), Some(ChangeKind::Lasting), "{changed:?}");
		}
	}
}

#[test]
fn refused_ring_is_asked_again_every_time() {
	let known = report(vec![ring()]);
	for outcome in [Outcome::Broken, Outcome::Failed, Outcome::Passed] {
		assert_eq!(known.kind(&seen(outcome)), Some(ChangeKind::Ring));
		assert_eq!(known.retry(&seen(outcome)), Some(TraceRetry::Untraced));
	}
}

#[test]
fn signal_costs_a_pass_1_more_traced_run_before_the_untraced_one() {
	let known = report(vec![Changed::Signal, ring()]);
	let passed = seen(Outcome::Passed);
	assert_eq!(known.retry(&passed), Some(TraceRetry::Traced));
	assert_eq!(
		known.retry(&Seen {
			is_signal_known: true,
			..passed
		}),
		Some(TraceRetry::Untraced)
	);
	let failed = seen(Outcome::Failed);
	assert_eq!(known.retry(&failed), Some(TraceRetry::Untraced));
	assert_eq!(known.kind(&failed), Some(ChangeKind::ByChance));
}

#[test]
fn signal_of_a_run_that_was_cut_does_not_count() {
	let known = called(0, vec![Changed::Signal], true);
	assert_eq!(known.kind(&seen(Outcome::Broken)), None);
}

#[test]
fn time_limit_counts_only_when_the_tracer_did_not_cost_the_time() {
	let over_limit = Seen {
		is_over_limit: true,
		..seen(Outcome::Broken)
	};
	assert_eq!(
		called(1_000, Vec::new(), true).kind(&over_limit),
		Some(ChangeKind::TimeLimit)
	);
	assert_eq!(called(10, Vec::new(), true).kind(&over_limit), None);
}

#[test]
fn first_refusal_of_a_command_is_kept() {
	let mut known = report(Vec::new());
	assert_eq!(known.refusal(), None);
	for reason in [Reason::Forbidden, Reason::Gone] {
		known.add(Report::not_traced(reason, None), false);
	}
	assert_eq!(known.refusal(), Some(Reason::Forbidden));
}

#[test]
fn lost_report_of_1_of_several_commands_makes_the_trace_unusable() {
	let mut known = report(Vec::new());
	known.lose();
	known.add(
		Report {
			trace: Ok(()),
			..Report::not_traced(Reason::Gone, None)
		},
		false,
	);
	assert_eq!(known.refusal(), Some(Reason::Gone));
}

#[test]
fn slowed_check_is_named_where_its_warning_stands_alone() {
	let warning = called(100_000, Vec::new(), false)
		.slowness(Outcome::Failed, 10 * SECOND)
		.unwrap();
	assert_eq!(
		warning.named("unit"),
		"unit: it ran traced, which made it slower"
	);
}

#[test]
fn only_a_failure_that_the_tracer_slowed_by_seconds_says_so() {
	let message = |call_count, outcome, spent| {
		called(call_count, Vec::new(), false)
			.slowness(outcome, spent)
			.map(|warning| warning.message)
	};
	assert_eq!(
		message(100_000, Outcome::Failed, 10 * SECOND).as_deref(),
		Some("it ran traced, which made it slower")
	);
	assert_eq!(message(100_000, Outcome::Passed, 10 * SECOND), None);
	assert_eq!(message(100_000, Outcome::Failed, 60 * SECOND), None);
	assert_eq!(message(10_000, Outcome::Failed, SECOND), None);
}
