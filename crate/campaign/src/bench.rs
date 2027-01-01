use std::collections::BTreeSet;
use std::mem;
use std::path::PathBuf;

use crate::answer::Answer;
use crate::asked::{Asked, OpenStep};
use crate::asker::Asker;
use crate::change::Change;
use crate::damage::shown;
use crate::difference::{Difference, difference_list};
use crate::difference_kind::DifferenceKind;
use crate::disturbed_difference::disturbed_difference_list;
use crate::evidence::kept;
use crate::joint_difference::joined;
use crate::project::refreshed;
use crate::record::{StepRecord, WalkFolder};
use crate::resolution::Resolution;
use crate::step::{Step, StepKind};
use crate::tree_state::TreeState;
use crate::trouble::Attempt;
use crate::truth::{PlainMap, Truth};
use crate::walk::Walk;

pub(crate) struct Bench<'run> {
	pub asker: Asker<'run>,
	pub flaky_set: BTreeSet<String>,
	pub head_map: PlainMap,
	pub open_folder: Option<WalkFolder>,
	pub record_folder: PathBuf,
	pub trouble_list: Vec<String>,
	pub truth: Truth<'run>,
	pub typical_ms: u64,
	pub unsteady_set: BTreeSet<String>,
	pub walk: Walk<'run>,
}

impl Bench<'_> {
	fn applied(&mut self, step: &Step) -> Attempt<()> {
		self.walk.apply(step.kind, &step.change_list)?;
		if step
			.change_list
			.iter()
			.any(|change| matches!(change, Change::Commit(_)))
		{
			self.trouble_list = refreshed(&self.asker.git, self.asker.plan)?;
		}
		Ok(())
	}

	fn difference_list(
		&mut self,
		open: &OpenStep,
		truth_map: &PlainMap,
		wanted: &TreeState,
	) -> Attempt<Vec<Difference>> {
		let OpenStep {
			asked,
			is_from_nothing,
			step,
		} = open;
		let judged = |question, answer: &Answer| {
			difference_list(self.asker.plan, question, answer, truth_map, &self.head_map)
		};
		let damage = (!asked.damage.is_empty())
			.then(|| Difference::new(DifferenceKind::Damage, None, shown(&asked.damage)));
		let open_list = asked
			.disturbed
			.iter()
			.flat_map(|answer| {
				disturbed_difference_list(step, answer, asked.is_hit, |question| {
					judged(question, answer)
				})
			})
			.chain(judged(step.question, &asked.answer))
			.chain(damage)
			.collect();
		let mut resolution = Resolution {
			asker: self.asker,
			flaky_set: &mut self.flaky_set,
			is_fresh_made: *is_from_nothing,
			is_from_nothing: *is_from_nothing,
			question: step.question,
			truth: &mut self.truth,
			truth_map,
			unsteady_set: &mut self.unsteady_set,
			wanted,
		};
		let mut found = Vec::new();
		for difference in joined(open_list) {
			found.extend(resolution.resolved(difference)?);
		}
		Ok(found)
	}

	pub(crate) fn finished(&mut self, open: OpenStep) -> Attempt<StepRecord> {
		self.applied(&open.step)?;
		self.walk.apply_disturbance(&open.step)?;
		let tree = TreeState::read(&self.asker.git, &self.truth.ignored_list)?;
		self.judged(open, tree)
	}

	fn judged(&mut self, open: OpenStep, tree: TreeState) -> Attempt<StepRecord> {
		let wanted = if open.step.question.is_of_index() {
			TreeState::staged(&self.asker.git, &self.truth.ignored_list)?
		} else {
			tree
		};
		let commit = self
			.walk
			.commit_list
			.get(self.walk.position)
			.cloned()
			.unwrap_or_default();
		let known_map = self.truth.asked(&wanted, &commit)?;
		let (truth_map, stale_list) = if open.is_from_nothing {
			let fresh_map = self.truth.asked_from_nothing(&wanted)?;
			let stale_list = stale_list(&known_map, &fresh_map);
			(fresh_map, stale_list)
		} else {
			(known_map, Vec::new())
		};
		self.truth.is_stale = !stale_list.is_empty();
		let mut difference = self.difference_list(&open, &truth_map, &wanted)?;
		difference.extend(stale_list);
		if self.truth.is_stale {
			self.truth.restarted()?;
		}
		difference.extend(self.refresh_trouble_list());
		let OpenStep {
			asked,
			is_from_nothing,
			step,
		} = open;
		let record = StepRecord {
			without_truth: without_truth(&asked.answer, &truth_map),
			answer: asked.answer,
			damage: asked.damage,
			difference,
			disturbed: asked.disturbed,
			flaky: self.flaky_set.iter().cloned().collect(),
			is_from_nothing,
			is_hit: asked.is_hit,
			step,
			truth: truth_map,
			unsteady: self.unsteady_set.iter().cloned().collect(),
		};
		self.noted(&record);
		kept(&self.record_folder, &record)?;
		Ok(record)
	}

	fn noted(&mut self, record: &StepRecord) {
		self.typical_ms = record.answer.full_ms().unwrap_or(self.typical_ms);
		self.flaky_set.extend(record.flaky.iter().cloned());
		self.unsteady_set.extend(record.unsteady.iter().cloned());
		self.walk.judged(record.step.question, &record.truth);
		if matches!(record.step.kind, StepKind::NextCommit | StepKind::Start) {
			self.head_map.clone_from(&record.truth);
		}
	}

	pub(crate) fn record(&mut self, step: Step, is_from_nothing: bool) -> Attempt<StepRecord> {
		self.applied(&step)?;
		self.walk.note_disturbance(&step)?;
		let (asked, tree) = Asked::of(self.asker, &step, self.typical_ms)?;
		let open = OpenStep {
			asked,
			is_from_nothing,
			step,
		};
		if let Some(folder) = &self.open_folder {
			folder.write_open(&open)?;
		}
		self.judged(open, tree)
	}

	fn refresh_trouble_list(&mut self) -> Vec<Difference> {
		mem::take(&mut self.trouble_list)
			.into_iter()
			.chain(mem::take(&mut self.truth.trouble_list))
			.map(|text| Difference::new(DifferenceKind::BrokenTool, None, text))
			.collect()
	}

	pub(crate) fn replayed(&mut self, record: &StepRecord) -> Attempt<()> {
		self.applied(&record.step)?;
		self.trouble_list.clear();
		self.walk.apply_disturbance(&record.step)?;
		self.noted(record);
		Ok(())
	}
}

fn stale_list(known_map: &PlainMap, fresh_map: &PlainMap) -> Vec<Difference> {
	fresh_map
		.iter()
		.filter(|(name, end)| {
			known_map
				.get(*name)
				.is_none_or(|known| known.verdict != end.verdict || known.failed != end.failed)
		})
		.map(|(name, _)| {
			Difference::new(
				DifferenceKind::StaleTruth,
				Some(name),
				"another answer from nothing".to_owned(),
			)
		})
		.collect()
}

fn without_truth(answer: &Answer, truth_map: &PlainMap) -> Vec<String> {
	answer
		.check
		.iter()
		.filter(|check| !truth_map.contains_key(&check.name))
		.map(|check| check.name.clone())
		.collect()
}
