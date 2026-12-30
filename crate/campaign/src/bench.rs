use std::fs;
use std::path::{Path, PathBuf};

use crate::answer::Answer;
use crate::asker::Asker;
use crate::change::Change;
use crate::damage::{Allowance, Surroundings, shown};
use crate::difference::{Difference, DifferenceKind, difference_list};
use crate::disturbed_difference::disturbed_difference_list;
use crate::project::refreshed;
use crate::record::StepRecord;
use crate::resolution::Resolution;
use crate::step::{Disturbance, Question, Step, StepKind};
use crate::tree_state::TreeState;
use crate::trouble::{Attempt, OnDisk as _};
use crate::truth::{PlainMap, Truth};
use crate::walk::Walk;

pub(crate) struct Bench<'run> {
	pub asker: Asker<'run>,
	pub head_map: PlainMap,
	pub record_folder: PathBuf,
	pub truth: Truth<'run>,
	pub typical_ms: u64,
	pub walk: Walk<'run>,
}

struct Asked {
	answer: Answer,
	damage: Vec<String>,
	disturbed: Vec<Answer>,
	tree: TreeState,
}

struct Disturbed {
	answer_list: Vec<Answer>,
	damage: Vec<String>,
	start: Surroundings,
}

impl Bench<'_> {
	fn allowance(&self, is_commit: bool, moved_list: Vec<PathBuf>) -> Attempt<Allowance> {
		Ok(Allowance {
			is_commit,
			moved_list,
			staged: is_commit
				.then(|| TreeState::staged(&self.asker.git, &[]))
				.transpose()?,
		})
	}

	pub(crate) fn applied(&mut self, step: &Step) -> Attempt<()> {
		self.walk.apply(step.kind, &step.change_list)?;
		if step
			.change_list
			.iter()
			.any(|change| matches!(change, Change::Commit(_)))
		{
			refreshed(&self.asker.git, self.asker.plan)?;
		}
		Ok(())
	}

	fn asked(&mut self, step: &Step) -> Attempt<Asked> {
		let git = self.asker.git;
		let plan = self.asker.plan;
		let base = git.place.repository();
		let is_commit = step.question == Question::Commit;
		let before = Surroundings::read(&git, plan)?;
		let mut moved_list = Vec::new();
		if let Disturbance::Edit(edit) = &step.disturbance {
			moved_list = edit.change.path_list();
			self.walk.noted(&edit.change)?;
		}
		let Disturbed {
			answer_list,
			mut damage,
			start,
		} = if step.disturbance == Disturbance::Nothing {
			Disturbed {
				answer_list: Vec::new(),
				damage: Vec::new(),
				start: before,
			}
		} else {
			self.disturbed(step, &before, moved_list)?
		};
		let answer = self.asker.answer(step.question)?;
		let after = Surroundings::read(&git, plan)?;
		let last_allowance = self.allowance(is_commit, Vec::new())?;
		damage.extend(start.damage_list(&after, &last_allowance));
		if !damage.is_empty() {
			start.repair(&after, &base, &last_allowance)?;
		}
		Ok(Asked {
			answer,
			damage,
			disturbed: answer_list,
			tree: after.tree,
		})
	}

	fn difference_list(
		&mut self,
		step: &Step,
		asked: &Asked,
		truth_map: &PlainMap,
		wanted: &TreeState,
		is_fresh_made: bool,
	) -> Attempt<Vec<Difference>> {
		let judged = |question, answer: &Answer| {
			difference_list(self.asker.plan, question, answer, truth_map, &self.head_map)
		};
		let damage = (!asked.damage.is_empty())
			.then(|| Difference::new(DifferenceKind::Damage, None, shown(&asked.damage)));
		let open_list = asked
			.disturbed
			.iter()
			.flat_map(|answer| {
				disturbed_difference_list(step, answer, |question| judged(question, answer))
			})
			.chain(judged(step.question, &asked.answer))
			.chain(damage);
		let mut resolution = Resolution {
			asker: self.asker,
			is_fresh_made,
			question: step.question,
			truth: &mut self.truth,
			truth_map,
			wanted,
		};
		open_list
			.map(|difference| resolution.resolved(difference))
			.collect()
	}

	fn disturbed(
		&self,
		step: &Step,
		before: &Surroundings,
		moved_list: Vec<PathBuf>,
	) -> Attempt<Disturbed> {
		let git = self.asker.git;
		let answer_list =
			self.asker
				.disturbed(&step.disturbance, step.question, self.typical_ms)?;
		let between = Surroundings::read(&git, self.asker.plan)?;
		let allowance = self.allowance(step.question == Question::Commit, moved_list)?;
		let damage = before.damage_list(&between, &allowance);
		if damage.is_empty() {
			return Ok(Disturbed {
				answer_list,
				damage,
				start: between,
			});
		}
		before.repair(&between, &git.place.repository(), &allowance)?;
		Ok(Disturbed {
			answer_list,
			damage,
			start: Surroundings::read(&git, self.asker.plan)?,
		})
	}

	fn kept(&self, record: &StepRecord) -> Attempt<()> {
		if record.difference.is_empty() {
			return Ok(());
		}
		let folder = self.record_folder.join(record.step.number.to_string());
		fs::create_dir_all(&folder).at("make", &folder)?;
		write(&folder.join("answer.txt"), &record.answer.raw)?;
		for (index, answer) in record.disturbed.iter().enumerate() {
			write(&folder.join(format!("disturbed.{index}.txt")), &answer.raw)?;
		}
		for check in &record.answer.check {
			if !check.log_text.is_empty() {
				let name = file_name(&check.name);
				write(&folder.join(format!("{name}.log.txt")), &check.log_text)?;
			}
		}
		for (check, end) in &record.truth {
			let name = file_name(check);
			write(&folder.join(format!("{name}.plain.txt")), &end.raw)?;
		}
		Ok(())
	}

	pub(crate) fn passed_commit(&mut self, step: &Step, truth_map: &PlainMap) {
		if matches!(step.kind, StepKind::NextCommit | StepKind::Start) {
			self.head_map.clone_from(truth_map);
		}
	}

	pub(crate) fn record(&mut self, step: Step, is_from_nothing: bool) -> Attempt<StepRecord> {
		self.applied(&step)?;
		let asked = self.asked(&step)?;
		let git = self.asker.git;
		let wanted = if step.question.is_of_index() {
			TreeState::staged(&git, &self.truth.ignored_list)?
		} else if asked.damage.is_empty() {
			asked.tree.clone()
		} else {
			TreeState::read(&git, &self.truth.ignored_list)?
		};
		let commit = self
			.walk
			.commit_list
			.get(self.walk.position)
			.cloned()
			.unwrap_or_default();
		let known_map = self.truth.asked(&wanted, &commit)?;
		let (truth_map, stale_list) = if is_from_nothing {
			let fresh_map = self.truth.asked_from_nothing(&wanted)?;
			let stale_list = stale_list(&known_map, &fresh_map);
			(fresh_map, stale_list)
		} else {
			(known_map, Vec::new())
		};
		self.truth.is_stale = !stale_list.is_empty();
		let mut difference =
			self.difference_list(&step, &asked, &truth_map, &wanted, is_from_nothing)?;
		difference.extend(stale_list);
		if self.truth.is_stale {
			self.truth.restarted()?;
		}
		self.typical_ms = asked.answer.wall_ms;
		self.passed_commit(&step, &truth_map);
		let record = StepRecord {
			without_truth: without_truth(&asked.answer, &truth_map),
			answer: asked.answer,
			damage: asked.damage,
			difference,
			disturbed: asked.disturbed,
			is_from_nothing,
			step,
			truth: truth_map,
		};
		self.kept(&record)?;
		Ok(record)
	}
}

fn file_name(name: &str) -> String {
	name.replace('/', "_")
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

fn write(path: &Path, text: &str) -> Attempt<()> {
	fs::write(path, text).at("write", path)
}
