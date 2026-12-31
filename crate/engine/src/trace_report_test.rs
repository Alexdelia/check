use trace::{Changed, Reason, Report};

use crate::ruling::Outcome;
use crate::trace_report::{TraceReport, TraceRetry};

fn report(changed_list: Vec<Changed>, was_cut: bool) -> TraceReport {
	let mut known = TraceReport::default();
	known.add(
		Report {
			changed_list,
			not_started: None,
			trace: Ok(()),
		},
		was_cut,
	);
	known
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
		let known = report(vec![changed.clone()], false);
		for outcome in [Outcome::Broken, Outcome::Failed, Outcome::Passed] {
			assert_eq!(
				known.retry(outcome, false),
				Some(TraceRetry::Untraced),
				"{changed:?} {outcome:?}"
			);
		}
		assert!(known.change().unwrap().is_lasting, "{changed:?}");
	}
}

#[test]
fn refused_ring_changes_no_pass() {
	let known = report(vec![Changed::AsyncRing], false);
	assert_eq!(known.retry(Outcome::Passed, false), None);
	assert_eq!(
		known.retry(Outcome::Failed, false),
		Some(TraceRetry::Untraced)
	);
	let change = known.change().unwrap();
	assert_eq!((change.is_by_chance, change.is_lasting), (false, false));
}

#[test]
fn signal_costs_a_pass_1_more_traced_run_before_the_untraced_one() {
	let known = report(vec![Changed::Signal, Changed::AsyncRing], false);
	assert_eq!(
		known.retry(Outcome::Passed, false),
		Some(TraceRetry::Traced)
	);
	assert_eq!(
		known.retry(Outcome::Passed, true),
		Some(TraceRetry::Untraced)
	);
	assert_eq!(
		known.retry(Outcome::Failed, false),
		Some(TraceRetry::Untraced)
	);
	assert!(known.change().unwrap().is_by_chance);
}

#[test]
fn signal_of_a_run_that_was_cut_does_not_count() {
	let known = report(vec![Changed::Signal], true);
	assert_eq!(known.retry(Outcome::Broken, false), None);
	assert_eq!(known.change(), None);
}

#[test]
fn first_refusal_of_a_command_is_kept() {
	let mut known = report(Vec::new(), false);
	assert_eq!(known.refusal(), None);
	for reason in [Reason::Forbidden, Reason::Gone] {
		known.add(
			Report {
				changed_list: Vec::new(),
				not_started: None,
				trace: Err(reason),
			},
			false,
		);
	}
	assert_eq!(known.refusal(), Some(Reason::Forbidden));
}
