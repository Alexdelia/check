use std::path::PathBuf;

use crate::byte_text::ByteText;
use crate::change::Change;
use crate::disturbance_choice::disturbance;
use crate::git::Git;
use crate::hand_edit::HandEdit;
use crate::plain_verdict::PlainVerdict;
use crate::plan::Plan;
use crate::random::Random;
use crate::step::{Disturbance, Question, Step, StepKind};
use crate::step_choice::{Chosen, StepChoice};
use crate::tree_state::FileState;
use crate::trouble::Attempt;
use crate::truth::PlainMap;
use crate::undo_stack::{Before, UndoStack, reversed};

pub(crate) struct Walk<'run> {
	pub commit_list: &'run [String],
	pub git: Git<'run>,
	pub hand_edit_list: &'run [HandEdit],
	pub is_edited_during: bool,
	pub plan: &'run Plan,
	pub position: usize,
	pub red_count: usize,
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
		self.is_edited_during = false;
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
				self.red_count = 0;
			}
		}
		if let StepKind::Undo(index) = kind {
			self.undo_stack.forget(index);
		} else if kind == StepKind::UndoAll {
			self.undo_stack.clear();
			self.red_count = 0;
		} else {
			self.undo_stack.push(group);
		}
		Ok(())
	}

	pub(crate) fn apply_disturbance(&mut self, step: &Step) -> Attempt<()> {
		if let Disturbance::Edit(edit) = &step.disturbance {
			self.apply(StepKind::Mutant, &edit.change_list)?;
			self.is_edited_during = true;
		}
		Ok(())
	}

	fn group_before(&self, change_list: &[Change]) -> Attempt<Vec<Before>> {
		let mut group = Vec::new();
		for change in change_list {
			self.remember(change, &mut group)?;
		}
		Ok(group)
	}

	pub(crate) fn judged(&mut self, question: Question, truth_map: &PlainMap) {
		if question.is_of_index() {
			return;
		}
		let is_red = truth_map
			.values()
			.any(|end| end.verdict == PlainVerdict::Failed);
		self.red_count = if is_red {
			self.red_count.saturating_add(1)
		} else {
			0
		};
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
		let question = if kind == StepKind::NextCommit || self.is_edited_during {
			Question::Full
		} else {
			asked
		};
		let disturbance = disturbance(&choice, kind, &change_list, &mut random)?;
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

	pub(crate) fn note_disturbance(&mut self, step: &Step) -> Attempt<()> {
		if let Disturbance::Edit(edit) = &step.disturbance {
			let group = self.group_before(&edit.change_list)?;
			self.undo_stack.push(group);
			self.is_edited_during = true;
		}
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

	pub(crate) fn reverse_list(&self, change_list: &[Change]) -> Attempt<Vec<Change>> {
		Ok(reversed(&self.group_before(change_list)?))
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
