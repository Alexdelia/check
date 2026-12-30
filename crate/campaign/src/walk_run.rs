use std::fs::{self, File};
use std::path::{Path, PathBuf};

use capture::Capture;
use clock::Clock;

use crate::bench::Bench;
use crate::difference::Difference;
use crate::git::Git;
use crate::hand_edit::hand_edit_list;
use crate::place::{EnvironmentMap, Place, removed};
use crate::plan::PlanFile;
use crate::project::Project;
use crate::record::{StepRecord, WalkFolder, WalkHead};
use crate::runner::Runner;
use crate::site::{Ground, Site};
use crate::step::{Disturbance, Question, Step, StepKind};
use crate::trouble::{Attempt, OnDisk as _, Trouble};
use crate::truth::PlainVerdict;

const FROM_NOTHING_EVERY: u64 = 25;
const REFUSED_SETTING: i32 = 78;
const SHOWN_LINE_COUNT: usize = 20;

pub(crate) struct WalkOrder {
	pub check: PathBuf,
	pub folder: PathBuf,
	pub is_resumed: bool,
	pub plan: PathBuf,
	pub seed: u64,
	pub step: u64,
}

pub(crate) struct World<'run> {
	pub capture: &'run dyn Capture,
	pub clock: &'run dyn Clock,
	pub environment: &'run EnvironmentMap,
	pub told: &'run mut dyn FnMut(&str) -> Attempt<()>,
}

impl WalkOrder {
	fn head(&self, file: &PlanFile, check: &Path, project: Project) -> WalkHead {
		WalkHead {
			check: check.display().to_string(),
			plan_name: file.name.clone(),
			plan_text: file.text.clone(),
			project,
			seed: self.seed,
		}
	}

	fn known_head(
		&self,
		folder: &WalkFolder,
		file: &PlanFile,
		check: &Path,
	) -> Attempt<Option<WalkHead>> {
		let Some(known) = folder.head()? else {
			return Ok(None);
		};
		let root = folder.root.display();
		if !self.is_resumed {
			return Err(Trouble::Usage(format!(
				"{root} holds a walk: `--resume`, or another folder"
			)));
		}
		if known != self.head(file, check, known.project.clone()) {
			return Err(Trouble::Usage(format!(
				"{root} holds a walk with another plan, seed or program: name another folder"
			)));
		}
		Ok(Some(known))
	}

	pub(crate) fn run(&self, world: &mut World<'_>) -> Attempt<bool> {
		let file = PlanFile::read(&self.plan)?;
		let check = program(&self.check)?;
		fs::create_dir_all(&self.folder).at("make", &self.folder)?;
		let root = self.folder.canonicalize().at("read", &self.folder)?;
		let _lock: File = locked(&root)?;
		let folder = WalkFolder { root: root.clone() };
		let known_head = self.known_head(&folder, &file, &check)?;
		let runner = Runner {
			capture: world.capture,
			clock: world.clock,
			limit: file.plan.limit(),
		};
		let source_folder = root.join("source/repo");
		let ground = Ground {
			environment: world.environment,
			plan: &file.plan,
			runner,
			source_folder: &source_folder,
		};
		let site = Site::new(&root, &check, &ground)?;
		let edit_list = hand_edit_list(&file.edit_folder())?;
		let known_list = folder.kept_step_list()?;
		let head = match known_head {
			Some(known) if !known_list.is_empty() => known,
			Some(_) | None => {
				let project = made_project(&root, &ground, &file, &check)?;
				site.made()?;
				let head = self.head(&file, &check, project);
				folder.write_head(&head)?;
				head
			}
		};
		let mut bench = site.bench(&head.project, &edit_list, self.seed);
		let first = head
			.project
			.commit_list
			.first()
			.cloned()
			.unwrap_or_default();
		resumed(&site, &mut bench, &first, &known_list)?;
		self.walked(&mut bench, &folder, known_list, world)
	}

	fn walked(
		&self,
		bench: &mut Bench<'_>,
		folder: &WalkFolder,
		known_list: Vec<StepRecord>,
		world: &mut World<'_>,
	) -> Attempt<bool> {
		let mut is_clean = known_list.iter().all(is_right);
		let done = u64::try_from(known_list.len()).unwrap_or(u64::MAX);
		drop(known_list);
		for number in done..=self.step {
			let step = if number == 0 {
				start_step()
			} else {
				bench.walk.next(number)?
			};
			let is_from_nothing = number > 0 && number.checked_rem(FROM_NOTHING_EVERY) == Some(0);
			let record = bench.record(step, is_from_nothing)?;
			if number == 0 {
				bench.truth.base_map.clone_from(&record.truth);
				refused_when_wrong(&record)?;
				refused_when_red(&record, &bench.asker.plan.image)?;
			}
			folder.append(&record)?;
			is_clean = is_clean && is_right(&record);
			(world.told)(&step_line(&record))?;
		}
		Ok(is_clean)
	}
}

pub(crate) fn is_right(record: &StepRecord) -> bool {
	!record
		.difference
		.iter()
		.any(|found| found.kind.is_about_check())
}

fn locked(root: &Path) -> Attempt<File> {
	let path = root.join("lock");
	let file = File::create(&path).at("write", &path)?;
	file.try_lock().map_err(|_error| {
		Trouble::Usage(format!(
			"another walk runs in {root}",
			root = root.display()
		))
	})?;
	Ok(file)
}

fn made_project(
	root: &Path,
	ground: &Ground<'_>,
	file: &PlanFile,
	check: &Path,
) -> Attempt<Project> {
	let place = |name: &str| {
		Place::new(
			root.join(name),
			ground.environment,
			&ground.plan.environment,
			&[],
		)
	};
	let (source, trial) = (place("source"), place("init"));
	removed(&root.join("record"))?;
	let git = |known| Git {
		place: known,
		runner: ground.runner,
	};
	Project::made(&git(&source), &git(&trial), file, check)
}

fn program(path: &Path) -> Attempt<PathBuf> {
	let full = path.canonicalize().at("read", path)?;
	let inner = full.join("bin/check");
	Ok(if inner.is_file() { inner } else { full })
}

fn refused_when_red(record: &StepRecord, image: &str) -> Attempt<()> {
	record
		.truth
		.iter()
		.find(|(_, end)| end.verdict != PlainVerdict::Passed)
		.map_or(Ok(()), |(name, end)| {
			if !end.failed.is_empty() {
				return Err(Trouble::Plan(format!(
					"the plain command of `{name}` is red before any edit (image `{image}`): {failed}",
					failed = end.failed.join(", ")
				)));
			}
			let text = end.raw.trim();
			let skipped = text.lines().count().saturating_sub(SHOWN_LINE_COUNT);
			Err(Trouble::Plan(format!(
				"the plain command of `{name}` is red before any edit (image `{image}`):\n{text}",
				text = text.lines().skip(skipped).collect::<Vec<_>>().join("\n")
			)))
		})
}

fn refused_when_wrong(record: &StepRecord) -> Attempt<()> {
	match (&record.answer.trouble, record.answer.code) {
		(Some(trouble), Some(REFUSED_SETTING)) => Err(Trouble::Plan(format!(
			"check refuses the setting of the plan: {trouble}"
		))),
		(Some(_) | None, Some(_) | None) => Ok(()),
	}
}

fn resumed(
	site: &Site<'_>,
	bench: &mut Bench<'_>,
	first: &str,
	known_list: &[StepRecord],
) -> Attempt<()> {
	let Some(start) = known_list.first() else {
		return Ok(());
	};
	site.reset(first)?;
	if !site.truth_place.is_ready() {
		bench.truth.restarted()?;
	}
	bench.truth.base_map.clone_from(&start.truth);
	for record in known_list {
		bench.applied(&record.step)?;
		bench.walk.apply_disturbance(&record.step)?;
		bench.typical_ms = record.answer.wall_ms;
		bench.passed_commit(&record.step, &record.truth);
	}
	Ok(())
}

pub(crate) const fn start_step() -> Step {
	Step {
		change_list: Vec::new(),
		disturbance: Disturbance::Nothing,
		kind: StepKind::Start,
		note: None,
		number: 0,
		question: Question::Full,
		what: String::new(),
	}
}

pub(crate) fn step_line(record: &StepRecord) -> String {
	let step = &record.step;
	let verdict = if record.answer.passed { "OK" } else { "KO" };
	let found = record
		.difference
		.iter()
		.map(difference_text)
		.collect::<Vec<_>>()
		.join(" | ");
	let disturbance = step
		.disturbance
		.text()
		.map_or_else(String::new, |text| format!(", {text}"));
	format!(
		"{number} {kind}: {what} | {question}{disturbance} {verdict} {wall_ms} ms{gap}{found}\n",
		gap = if found.is_empty() { "" } else { " | " },
		kind = step.kind.text(),
		number = step.number,
		question = step.question.text(),
		wall_ms = record.answer.wall_ms,
		what = step.what
	)
}

pub(crate) fn difference_text(found: &Difference) -> String {
	let place = [found.check.clone(), Some(found.test.join(", "))]
		.into_iter()
		.flatten()
		.filter(|text| !text.is_empty())
		.collect::<Vec<_>>()
		.join(" ");
	format!(
		"{kind}: {place}{gap}({detail})",
		detail = found.detail.replace('\n', " "),
		gap = if place.is_empty() { "" } else { " " },
		kind = found.kind.text()
	)
}
