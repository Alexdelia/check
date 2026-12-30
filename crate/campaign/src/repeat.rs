use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::difference::{Difference, DifferenceKind};
use crate::plan::Plan;
use crate::project::Project;
use crate::record::{StepRecord, WalkFolder, WalkHead, json_text};
use crate::runner::Runner;
use crate::site::{Ground, Site};
use crate::step::Step;
use crate::trouble::{Attempt, OnDisk as _, Trouble};
use crate::walk_run::{World, difference_text, start_step};

const REPEAT_FOLDER: &str = "repeat";

pub(crate) struct RepeatOrder {
	pub folder: PathBuf,
	pub limit: usize,
	pub step: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Smallest {
	pub asked: usize,
	pub difference: Difference,
	pub is_seen: bool,
	pub step_list: Vec<Step>,
}

struct Attempts<'run, 'site> {
	first_commit: &'run str,
	left: usize,
	project: &'run Project,
	site: &'run Site<'site>,
	wanted: Difference,
}

impl Attempts<'_, '_> {
	fn is_shown(&mut self, step_list: &[&Step]) -> Attempt<bool> {
		let Some(rest) = self.left.checked_sub(1) else {
			return Ok(false);
		};
		self.left = rest;
		self.site.emptied(self.first_commit)?;
		let mut bench = self.site.bench(self.project, &[], 0);
		let start = bench.record(start_step(), false)?;
		bench.truth.base_map.clone_from(&start.truth);
		let mut last = Some(start);
		for step in step_list {
			last = Some(bench.record((*step).clone(), false)?);
		}
		Ok(last.is_some_and(|record| shows(&record, &self.wanted)))
	}

	fn smallest<'step>(&mut self, all: &'step [&'step Step]) -> Attempt<Option<Vec<&'step Step>>> {
		let mut width = 1_usize;
		let mut found: Vec<&Step> = loop {
			let from = all.len().saturating_sub(width);
			let part = all.get(from..).unwrap_or_default();
			if self.is_shown(part)? {
				break part.to_vec();
			}
			if width >= all.len() || self.left == 0 {
				return Ok(None);
			}
			width = width.saturating_mul(3);
		};
		let mut at = found.len().saturating_sub(1);
		while let Some(before) = at.checked_sub(1) {
			at = before;
			let mut fewer = found.clone();
			let _: &Step = fewer.remove(at);
			if self.is_shown(&fewer)? {
				found = fewer;
			}
		}
		Ok(Some(found))
	}
}

impl RepeatOrder {
	pub(crate) fn run(&self, world: &mut World<'_>) -> Attempt<bool> {
		let folder = WalkFolder {
			root: self.folder.canonicalize().at("read", &self.folder)?,
		};
		let head = folder.known_head()?;
		let record_list = folder.kept_step_list()?;
		let record = record_list
			.iter()
			.find(|record| record.step.number == self.step)
			.ok_or_else(|| {
				Trouble::Usage(format!("the walk has no step {step}", step = self.step))
			})?;
		let wanted = worst(record).ok_or_else(|| {
			Trouble::Usage(format!("step {step} shows no difference", step = self.step))
		})?;
		let plan: Plan =
			toml::from_str(&head.plan_text).map_err(|error| Trouble::Plan(format!("{error}")))?;
		let source_folder = folder.root.join("source/repo");
		let ground = Ground {
			environment: world.environment,
			plan: &plan,
			runner: Runner {
				capture: world.capture,
				clock: world.clock,
				limit: plan.limit(),
			},
			source_folder: &source_folder,
		};
		let all: Vec<&Step> = record_list
			.iter()
			.map(|known| &known.step)
			.filter(|step| step.number > 0 && step.number <= self.step)
			.collect();
		let smallest = self.searched(
			&head,
			&ground,
			&folder.root.join(REPEAT_FOLDER),
			&all,
			wanted,
		)?;
		(world.told)(&smallest.text())?;
		Ok(smallest.is_seen)
	}

	fn searched(
		&self,
		head: &WalkHead,
		ground: &Ground<'_>,
		root: &Path,
		all: &[&Step],
		wanted: Difference,
	) -> Attempt<Smallest> {
		fs::create_dir_all(root).at("make", root)?;
		let site = Site::new(root, head.check.as_ref(), ground)?;
		site.made()?;
		let mut attempts = Attempts {
			first_commit: head
				.project
				.commit_list
				.first()
				.map_or("HEAD", String::as_str),
			left: self.limit,
			project: &head.project,
			site: &site,
			wanted: wanted.clone(),
		};
		let found = attempts.smallest(all)?;
		let smallest = Smallest {
			asked: self.limit.saturating_sub(attempts.left),
			difference: wanted,
			is_seen: found.is_some(),
			step_list: found.unwrap_or_default().into_iter().cloned().collect(),
		};
		let path = root.join(format!("{step}.json", step = self.step));
		fs::write(&path, json_text(&smallest)?).at("write", &path)?;
		Ok(smallest)
	}
}

impl Smallest {
	pub(crate) fn read(folder: &WalkFolder, step: u64) -> Option<Self> {
		let path = folder.root.join(REPEAT_FOLDER).join(format!("{step}.json"));
		serde_json::from_slice(&fs::read(path).ok()?).ok()
	}

	pub(crate) fn text(&self) -> String {
		let head = difference_text(&self.difference);
		if !self.is_seen {
			return format!(
				"not seen again in {asked} tries: {head}\n",
				asked = self.asked
			);
		}
		let line_list = self.step_list.iter().map(|step| {
			let disturbance = step
				.disturbance
				.text()
				.map_or_else(String::new, |text| format!(", {text}"));
			format!(
				"  {number} {kind}: {what} | {question}{disturbance}\n",
				kind = step.kind.text(),
				number = step.number,
				question = step.question.text(),
				what = step.what
			)
		});
		iter::once(format!(
			"seen again with {count} of the steps, {asked} tries: {head}\n",
			asked = self.asked,
			count = self.step_list.len()
		))
		.chain(line_list)
		.collect()
	}
}

fn shows(record: &StepRecord, wanted: &Difference) -> bool {
	record.difference.iter().any(|found| {
		found.kind == wanted.kind
			&& found.check == wanted.check
			&& (wanted.test.is_empty() || wanted.test.iter().any(|test| found.test.contains(test)))
	})
}

fn worst(record: &StepRecord) -> Option<Difference> {
	record
		.difference
		.iter()
		.filter(|found| found.kind.is_about_check())
		.min_by_key(|found| match found.kind {
			DifferenceKind::WrongPass => 0_u8,
			DifferenceKind::MissedTest => 1,
			DifferenceKind::Damage => 2,
			DifferenceKind::NoAnswer => 3,
			DifferenceKind::BrokenTool
			| DifferenceKind::ChangedDuring
			| DifferenceKind::Contradiction
			| DifferenceKind::FalseFail
			| DifferenceKind::FalseTest
			| DifferenceKind::FlakyTruth
			| DifferenceKind::NoVerdict
			| DifferenceKind::RedBase
			| DifferenceKind::StaleTruth => 4,
		})
		.cloned()
}
