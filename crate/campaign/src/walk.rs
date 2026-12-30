use std::path::PathBuf;
use std::slice;

use crate::byte_text::ByteText;
use crate::change::Change;
use crate::git::Git;
use crate::hand_edit::HandEdit;
use crate::plan::Plan;
use crate::random::Random;
use crate::step::{Disturbance, DuringEdit, Question, Step, StepKind, StopSignal, Stopped};
use crate::step_choice::{Chosen, StepChoice};
use crate::tree_state::FileState;
use crate::trouble::Attempt;
use crate::undo_stack::{Before, UndoStack};

const PERCENT_LIST: [u32; 7] = [2, 10, 25, 45, 65, 85, 98];

pub(crate) struct Walk<'run> {
	pub commit_list: &'run [String],
	pub git: Git<'run>,
	pub hand_edit_list: &'run [HandEdit],
	pub plan: &'run Plan,
	pub position: usize,
	pub seed: u64,
	pub undo_stack: UndoStack,
}

impl Walk<'_> {
	pub(crate) fn apply(&mut self, kind: StepKind, change_list: &[Change]) -> Attempt<()> {
		let is_undoable = !matches!(
			kind,
			StepKind::Ignored
				| StepKind::NextCommit
				| StepKind::Touch
				| StepKind::Undo(_)
				| StepKind::UndoAll
				| StepKind::Visit
		);
		let mut group = Vec::new();
		for change in change_list {
			if is_undoable && !matches!(change, Change::Stage(_)) {
				self.remember(change, &mut group)?;
			}
			change.apply(&self.git)?;
			if let Change::Commit(id) = change {
				self.position = self
					.commit_list
					.iter()
					.position(|known| known == id)
					.unwrap_or(self.position);
				self.undo_stack.clear();
			}
		}
		if let StepKind::Undo(index) = kind {
			self.undo_stack.forget(index);
		} else if kind == StepKind::UndoAll {
			self.undo_stack.clear();
		} else {
			self.undo_stack.push(group);
		}
		Ok(())
	}

	pub(crate) fn apply_disturbance(&mut self, step: &Step) -> Attempt<()> {
		if let Disturbance::Edit(edit) = &step.disturbance {
			self.apply(StepKind::Mutant, slice::from_ref(&edit.change))?;
		}
		Ok(())
	}

	pub(crate) fn next(&self, number: u64) -> Attempt<Step> {
		let mut random = Random::of_step(self.seed, number);
		let choice = StepChoice::new(self)?;
		let Chosen {
			change_list,
			kind,
			note,
			what,
		} = choice.chosen(&mut random)?;
		let asked = random
			.weighted(&[
				(60, Question::Full),
				(18, Question::Touched),
				(13, Question::Staged),
				(9, Question::Commit),
			])
			.copied()
			.unwrap_or(Question::Full);
		let disturbing = disturbance(&choice, &mut random)?;
		let is_next_commit = kind == StepKind::NextCommit;
		let question = if is_next_commit {
			Question::Full
		} else {
			asked
		};
		let disturbance = if is_next_commit && matches!(disturbing, Disturbance::Edit(_)) {
			Disturbance::Nothing
		} else {
			disturbing
		};
		let staged = question
			.is_of_index()
			.then(|| self.staged(&change_list, &mut random));
		Ok(Step {
			change_list: change_list.into_iter().chain(staged).collect(),
			disturbance,
			kind,
			note,
			number,
			question,
			what,
		})
	}

	pub(crate) fn noted(&mut self, change: &Change) -> Attempt<()> {
		let mut group = Vec::new();
		self.remember(change, &mut group)?;
		self.undo_stack.push(group);
		Ok(())
	}

	fn remember(&self, change: &Change, group: &mut Vec<Before>) -> Attempt<()> {
		for path in change.path_list() {
			if group.iter().any(|before| before.path == path) {
				continue;
			}
			let state = FileState::read(&self.git.place.repository().join(&path))?;
			group.push(Before { path, state });
		}
		Ok(())
	}

	fn staged(&self, change_list: &[Change], random: &mut Random) -> Change {
		let new_list = change_list.iter().flat_map(Change::path_list);
		let mut path_list: Vec<PathBuf> = self
			.undo_stack
			.path_list()
			.into_iter()
			.chain(new_list)
			.collect();
		path_list.sort_unstable();
		path_list.dedup();
		let ignored = |path: &PathBuf| self.plan.ignored.iter().any(|input| input.path == *path);
		path_list.retain(|path| !ignored(path));
		if random.chance(40) {
			path_list.retain(|_| random.chance(50));
		}
		Change::Stage(
			path_list
				.iter()
				.map(|path| ByteText::of_path(path))
				.collect(),
		)
	}
}

fn disturbance(choice: &StepChoice<'_>, random: &mut Random) -> Attempt<Disturbance> {
	let percent = random.choice(&PERCENT_LIST).copied().unwrap_or(50);
	let roll = random.below(100);
	let stop = |signal| Disturbance::Stop(Stopped { percent, signal });
	Ok(match roll {
		0..=5 => Disturbance::Again,
		6..=10 => Disturbance::Beside(random.below(4).saturating_add(2)),
		11..=16 => choice
			.mutant(random)?
			.and_then(|chosen| chosen.change_list.into_iter().next())
			.map_or(Disturbance::Nothing, |change| {
				Disturbance::Edit(DuringEdit { change, percent })
			}),
		17..=19 => stop(StopSignal::Interrupt),
		20..=22 => stop(StopSignal::Terminate),
		23..=26 => stop(StopSignal::Kill),
		_ => Disturbance::Nothing,
	})
}
