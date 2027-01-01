use crate::change::Change;
use crate::damage::damage_list;
use crate::git::Git;
use crate::plan::Plan;
use crate::surroundings::Surroundings;
use crate::tree_state::TreeState;
use crate::trouble::Attempt;

pub(crate) struct Watch<'run> {
	git: Git<'run>,
	known: Surroundings,
	plan: &'run Plan,
}

impl<'run> Watch<'run> {
	pub(crate) fn damage(&mut self) -> Attempt<Vec<String>> {
		let after = self.known.read_after(&self.git, self.plan)?;
		let found = damage_list(&self.known, &after);
		self.known = if found.is_empty() {
			after
		} else {
			self.known.repair(&after, &self.git.place.repository())?;
			Surroundings::read(&self.git, self.plan)?
		};
		Ok(found)
	}

	pub(crate) fn expecting(self, change_list: &[Change]) -> Self {
		Self {
			known: self.known.after_edit(change_list),
			..self
		}
	}

	pub(crate) fn start(git: Git<'run>, plan: &'run Plan) -> Attempt<Self> {
		Ok(Self {
			git,
			known: Surroundings::read(&git, plan)?,
			plan,
		})
	}

	pub(crate) fn tree(self) -> TreeState {
		self.known.tree
	}
}
