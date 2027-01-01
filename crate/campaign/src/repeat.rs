use std::fs::{self, File};
use std::path::{Path, PathBuf};

use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;
use crate::judged_program::JudgedProgram;
use crate::plan::Plan;
use crate::project::Project;
use crate::record::{StepRecord, WalkFolder, WalkHead, json_text};
use crate::runner::Runner;
use crate::sandbox::refused_outside;
use crate::site::{Ground, Site};
use crate::smallest::{REPEAT_FOLDER, Smallest};
use crate::step_search::StepSearch;
use crate::trouble::{Attempt, OnDisk as _, Trouble};
use crate::walk_run::{World, locked, start_step};

pub(crate) struct RepeatOrder {
	pub check: Option<PathBuf>,
	pub folder: PathBuf,
	pub limit: usize,
	pub step: u64,
}

struct Attempts<'run, 'site> {
	first_commit: &'run str,
	number: u64,
	project: &'run Project,
	site: &'run Site<'site>,
	wanted: Difference,
}

impl Attempts<'_, '_> {
	fn is_shown(&self, record_list: &[&StepRecord]) -> Attempt<bool> {
		self.site.emptied(self.first_commit)?;
		let mut bench = self.site.bench(self.project, &[], 0);
		let start = bench.record(start_step(), false)?;
		bench.truth.base_map.clone_from(&start.truth);
		let mut last = Some(start);
		for known in record_list {
			let is_from_nothing = known.is_from_nothing && known.step.number == self.number;
			last = Some(bench.record(known.step.clone(), is_from_nothing)?);
		}
		Ok(last.is_some_and(|record| shows(&record, &self.wanted)))
	}
}

impl RepeatOrder {
	fn kept(&self, folder: &WalkFolder, smallest: &Smallest) -> Attempt<()> {
		let name = format!("{step}.json", step = self.step);
		let path = folder.root.join(REPEAT_FOLDER).join(name);
		fs::write(&path, json_text(smallest)?).at("write", &path)
	}

	pub(crate) fn run(&self, world: &mut World<'_>) -> Attempt<bool> {
		let folder = WalkFolder {
			root: self.folder.canonicalize().at("read", &self.folder)?,
		};
		let head = folder.known_head()?;
		let record_list = folder.step_list()?;
		let wanted = self.wanted(&record_list)?;
		let plan: Plan =
			toml::from_str(&head.plan_text).map_err(|error| Trouble::Plan(format!("{error}")))?;
		refused_outside(&plan, world.environment)?;
		let runner = Runner {
			capture: world.capture,
			clock: world.clock,
			limit: plan.limit(),
		};
		let source_folder = folder.root.join("source/repo");
		let ground = Ground {
			environment: world.environment,
			plan: &plan,
			runner,
			source_folder: &source_folder,
		};
		let program = self.check.as_ref().unwrap_or(&head.check);
		let check = JudgedProgram::read(program, &folder.root, &ground)?;
		let all: Vec<&StepRecord> = record_list
			.iter()
			.filter(|known| known.step.number > 0 && known.step.number <= self.step)
			.collect();
		let smallest = self.searched(
			&head,
			&check.path,
			&ground,
			&folder.root.join(REPEAT_FOLDER),
			&all,
			wanted,
		)?;
		if check.content == head.check_content {
			self.kept(&folder, &smallest)?;
		} else {
			(world.told)("not the `check` of the walk, the report stays as it is\n")?;
		}
		(world.told)(&smallest.text())?;
		Ok(smallest.is_seen)
	}

	fn searched(
		&self,
		head: &WalkHead,
		check: &Path,
		ground: &Ground<'_>,
		root: &Path,
		all: &[&StepRecord],
		wanted: Difference,
	) -> Attempt<Smallest> {
		fs::create_dir_all(root).at("make", root)?;
		let _lock: File = locked(root)?;
		let site = Site::new(root, check, ground)?;
		site.made()?;
		let attempts = Attempts {
			first_commit: head
				.project
				.commit_list
				.first()
				.map_or("HEAD", String::as_str),
			number: self.step,
			project: &head.project,
			site: &site,
			wanted: wanted.clone(),
		};
		let mut search = StepSearch {
			is_cut: false,
			is_shown: |part: &[&StepRecord]| attempts.is_shown(part),
			left: self.limit,
		};
		let found = search.shortest(all)?;
		let smallest = Smallest {
			asked: self.limit.saturating_sub(search.left),
			difference: wanted,
			is_cut: search.is_cut,
			is_seen: found.is_some(),
			step_list: found
				.unwrap_or_default()
				.into_iter()
				.map(|known| known.step.clone())
				.collect(),
		};
		Ok(smallest)
	}

	fn wanted(&self, record_list: &[StepRecord]) -> Attempt<Difference> {
		let record = record_list
			.iter()
			.find(|record| record.step.number == self.step)
			.ok_or_else(|| {
				Trouble::Usage(format!("the walk has no step {step}", step = self.step))
			})?;
		worst(record).ok_or_else(|| {
			Trouble::Usage(format!("step {step} shows no difference", step = self.step))
		})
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
			DifferenceKind::EndlessPass => 1,
			DifferenceKind::MissedTest => 2,
			DifferenceKind::Damage => 3,
			DifferenceKind::NoAnswer => 4,
			DifferenceKind::BrokenTool
			| DifferenceKind::ChangedDuring
			| DifferenceKind::Contradiction
			| DifferenceKind::FalseFail
			| DifferenceKind::FalseTest
			| DifferenceKind::FlakyTruth
			| DifferenceKind::NoPlain
			| DifferenceKind::NoRoom
			| DifferenceKind::NoVerdict
			| DifferenceKind::RedBase
			| DifferenceKind::Refused
			| DifferenceKind::StaleTruth
			| DifferenceKind::Unsteady => 5,
		})
		.cloned()
}
