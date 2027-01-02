use std::sync::Arc;

use plan::{PlanState, PlannedCheck};
use setting::{CacheRule, Promise, is_closed};
use trace::probe;

use crate::check_end::Warning;

const HELP: &str = "check doctor";

pub(crate) fn needs_a_trace(planned: &PlannedCheck) -> bool {
	let check = &planned.check;
	let PlanState::Ready(ready) = &planned.state else {
		return false;
	};
	let is_known =
		check.promise == Promise::Given || (is_closed(check) && !ready.environment.starts_script);
	check.cache != CacheRule::Never && !is_known
}

pub(crate) fn planned_refusal(check_list: &[Arc<PlannedCheck>]) -> Option<String> {
	let _: usize = unproven_count(check_list)?;
	let reason = probe().err()?.to_string();
	refusal_warning(check_list, &reason).map(|warning| warning.message)
}

pub(crate) fn refusal_warning(check_list: &[Arc<PlannedCheck>], reason: &str) -> Option<Warning> {
	let count = unproven_count(check_list)?;
	let message = if count == 1 {
		format!("1 check runs every time: cannot trace what it reads, {reason}")
	} else {
		format!("{count} checks run every time: cannot trace what they read, {reason}")
	};
	Some(Warning {
		help: Some(HELP.to_owned()),
		..Warning::new(message)
	})
}

fn runs(planned: &PlannedCheck) -> bool {
	matches!(&planned.state, PlanState::Ready(ready) if !ready.run_list.is_empty())
}

fn unproven_count(check_list: &[Arc<PlannedCheck>]) -> Option<usize> {
	let count = check_list
		.iter()
		.filter(|planned| runs(planned) && needs_a_trace(planned))
		.count();
	(count > 0).then_some(count)
}
