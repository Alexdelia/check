use std::fs;

use crate::change::{Change, Manner, write};
use crate::random::Random;
use crate::step::StepKind;
use crate::step_choice::{Chosen, StepChoice};

const BACK_PERCENT: u64 = 65;
const RED_PERCENT: u64 = 45;
const STILL_RED_PERCENT: u64 = 75;

pub(crate) fn all_undone(choice: &StepChoice<'_>) -> Option<Chosen> {
	let ignored = choice.walk.plan.ignored.iter().filter_map(|input| {
		let known = fs::read(choice.full(&input.path)).ok();
		(known.as_deref() != Some(input.text.as_bytes())).then(|| {
			write(
				&input.path,
				input.text.clone().into_bytes(),
				Manner::InPlace,
			)
		})
	});
	let change_list: Vec<Change> = choice
		.walk
		.undo_stack
		.undo_all()
		.into_iter()
		.chain(ignored)
		.collect();
	(!change_list.is_empty()).then(|| {
		Chosen::new(
			StepKind::UndoAll,
			"every edit since the commit".to_owned(),
			change_list,
		)
	})
}

pub(crate) fn back(choice: &StepChoice<'_>, random: &mut Random) -> Option<Chosen> {
	let last = choice.walk.undo_stack.count().checked_sub(1);
	if let Some(index) = last.filter(|_| choice.walk.is_edited_during)
		&& random.chance(BACK_PERCENT)
	{
		return Some(undone(choice, index));
	}
	let percent = match choice.walk.red_count {
		0 => 0,
		1 => RED_PERCENT,
		_ => STILL_RED_PERCENT,
	};
	if random.chance(percent) {
		all_undone(choice)
	} else {
		None
	}
}

pub(crate) fn undone(choice: &StepChoice<'_>, index: usize) -> Chosen {
	let change_list = choice.walk.undo_stack.undo(index);
	let what = change_list
		.iter()
		.flat_map(Change::path_list)
		.map(|path| path.display().to_string())
		.collect::<Vec<_>>()
		.join(", ");
	Chosen::new(StepKind::Undo(index), what, change_list)
}
