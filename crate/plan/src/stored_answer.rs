use std::io;

use setting::{CacheRule, Check};
use verdict::{CheckMemory, VerdictStore};

use crate::age_limit::age_limit;
use crate::answer::{Answer, Trust};
use crate::basis::Basis;
use crate::identity::Identity;
use crate::planner::Planner;
use crate::recorded_memory::RecordedMemory;
use crate::unit::Unit;

pub(crate) fn stored_answer<'unit>(
	planner: &Planner<'_>,
	check: &Check,
	unit_list: Vec<Unit<'unit>>,
	identity: &Identity<'_>,
	(recorded, basis): (Option<&RecordedMemory>, &Basis),
	store: Option<&VerdictStore>,
) -> io::Result<Answer<'unit>> {
	let memory = store
		.map(|known| memory(planner, check, identity, known))
		.transpose()?
		.flatten();
	let trust = match (recorded, store) {
		_ if memory.is_none() => Trust::default(),
		(Some(known), _) => known.trust_in(planner.workspace, basis.unrecorded()),
		(None, Some(known)) if check.is_cargo_build() => {
			RecordedMemory::read(known, &identity.key)?
				.trust_in(planner.workspace, basis.unrecorded())
		}
		(None, _) => Trust::FULL,
	};
	let mut answer = Answer::of(unit_list, memory.as_ref(), planner.now, trust)?;
	if recorded.is_some()
		&& trust.pass
		&& check.cache == CacheRule::Content
		&& planner.survey.view.is_disk
	{
		answer.pass_all();
	}
	Ok(answer)
}

fn memory(
	planner: &Planner<'_>,
	check: &Check,
	identity: &Identity<'_>,
	store: &VerdictStore,
) -> io::Result<Option<CheckMemory>> {
	if planner.option.force || check.cache == CacheRule::Never {
		return Ok(None);
	}
	store
		.memory(&identity.key, age_limit(check.cache))
		.map(Some)
}
