use crate::change::{Change, NewContent};
use crate::random::Random;
use crate::step::{Disturbance, DuringEdit, StepKind, StopSignal, Stopped};
use crate::step_choice::StepChoice;
use crate::tree_state::FileState;
use crate::trouble::Attempt;

const PERCENT_LIST: [u32; 7] = [2, 10, 25, 45, 65, 85, 98];

pub(crate) fn disturbance(
	choice: &StepChoice<'_>,
	kind: StepKind,
	change_list: &[Change],
	random: &mut Random,
) -> Attempt<Disturbance> {
	let percent = random.choice(&PERCENT_LIST).copied().unwrap_or(50);
	if random.chance(edit_percent(choice, kind)) {
		let found = during_list(choice, kind, change_list, random)?;
		if !found.is_empty() {
			return Ok(Disturbance::Edit(DuringEdit {
				change_list: found,
				percent,
			}));
		}
	}
	let stop = |signal| Disturbance::Stop(Stopped { percent, signal });
	Ok(match random.below(100) {
		0..=5 => Disturbance::Again,
		6..=11 => Disturbance::Beside(random.below(4).saturating_add(2)),
		12..=15 => stop(StopSignal::Interrupt),
		16..=19 => stop(StopSignal::Terminate),
		20..=24 => stop(StopSignal::Kill),
		_ => Disturbance::Nothing,
	})
}

fn during_list(
	choice: &StepChoice<'_>,
	kind: StepKind,
	change_list: &[Change],
	random: &mut Random,
) -> Attempt<Vec<Change>> {
	if is_undo(kind) || random.chance(50) {
		let known = undoing_list(choice, kind, change_list, random)?;
		if !known.is_empty() {
			return Ok(known);
		}
	}
	let Some(chosen) = choice.mutant(random)? else {
		return Ok(Vec::new());
	};
	chosen
		.change_list
		.into_iter()
		.map(|change| with_mode(choice, change))
		.collect()
}

const fn edit_percent(choice: &StepChoice<'_>, kind: StepKind) -> u64 {
	if matches!(kind, StepKind::NextCommit) {
		0
	} else if is_undo(kind) {
		40
	} else if choice.walk.red_count == 0 {
		25
	} else {
		10
	}
}

const fn is_undo(kind: StepKind) -> bool {
	matches!(kind, StepKind::Undo(_) | StepKind::UndoAll)
}

fn undoing_list(
	choice: &StepChoice<'_>,
	kind: StepKind,
	change_list: &[Change],
	random: &mut Random,
) -> Attempt<Vec<Change>> {
	let walk = choice.walk;
	let has_own = !matches!(
		kind,
		StepKind::Ignored | StepKind::Start | StepKind::Touch | StepKind::Visit
	);
	if has_own && (is_undo(kind) || random.chance(70)) {
		return walk.reverse_list(change_list);
	}
	let index = random.below(walk.undo_stack.count());
	Ok(walk.undo_stack.undo(index))
}

fn with_mode(choice: &StepChoice<'_>, change: Change) -> Attempt<Change> {
	let Change::Write(new) = change else {
		return Ok(change);
	};
	let state = FileState::read(&choice.full(&new.path.path()))?;
	Ok(Change::Write(NewContent {
		is_executable: state.map(|known| known.is_executable()),
		..new
	}))
}
