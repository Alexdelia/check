use std::fs::{self, File};
use std::path::{Path, PathBuf};

use capture::Capture;
use clock::Clock;

use crate::bench::Bench;
use crate::git::Git;
use crate::git_lock::unlocked;
use crate::hand_edit::hand_edit_list;
use crate::judged_program::JudgedProgram;
use crate::place::{EnvironmentMap, removed};
use crate::plain_verdict::PlainVerdict;
use crate::plan::PlanFile;
use crate::project::Project;
use crate::record::{StepRecord, WalkFolder, WalkHead};
use crate::runner::Runner;
use crate::sandbox::refused_outside;
use crate::site::{Ground, Site};
use crate::step::{Disturbance, Question, Step, StepKind};
use crate::step_text::step_line;
use crate::trouble::{Attempt, OnDisk as _, Trouble};

const REFUSED_SETTING: i32 = 78;
const SHOWN_LINE_COUNT: usize = 20;

pub(crate) struct WalkOrder {
	pub check: PathBuf,
	pub folder: PathBuf,
	pub from_nothing: u64,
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
	fn head(&self, file: &PlanFile, check: &JudgedProgram, project: Project) -> WalkHead {
		WalkHead {
			check: check.path.clone(),
			check_content: check.content.clone(),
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
		check: &JudgedProgram,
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
		refused_outside(&file.plan, world.environment)?;
		fs::create_dir_all(&self.folder).at("make", &self.folder)?;
		let root = self.folder.canonicalize().at("read", &self.folder)?;
		let _lock: File = locked(&root)?;
		let folder = WalkFolder { root: root.clone() };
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
		let check = JudgedProgram::read(&self.check, &root, &ground)?;
		let known_head = self.known_head(&folder, &file, &check)?;
		let site = Site::new(&root, &check.path, &ground)?;
		let edit_list = hand_edit_list(&file.edit_folder())?;
		let known_list = folder.kept_step_list()?;
		let head = match known_head {
			Some(known) if !known_list.is_empty() => known,
			Some(_) | None => {
				let project = made_project(&root, &ground, &file, &check.path)?;
				site.made()?;
				let head = self.head(&file, &check, project);
				folder.write_head(&head)?;
				head
			}
		};
		let mut bench = Bench {
			open_folder: Some(folder.clone()),
			..site.bench(&head.project, &edit_list, self.seed)
		};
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
		let mut open_step = folder.open_step()?.filter(|open| open.step.number == done);
		for number in done..=self.step {
			let record = if let Some(open) = open_step.take() {
				bench.finished(open)?
			} else {
				let step = if number == 0 {
					start_step()
				} else {
					bench.walk.next(number)?
				};
				let is_from_nothing =
					number > 0 && number.checked_rem(self.from_nothing) == Some(0);
				bench.record(step, is_from_nothing)?
			};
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

pub(crate) fn locked(root: &Path) -> Attempt<File> {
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
	let (source, trial) = (
		ground.place(root.join("source")),
		ground.place(root.join("init")),
	);
	removed(&root.join("record"))?;
	let git = |known| Git {
		place: known,
		runner: ground.runner,
	};
	Project::made(&git(&source), &git(&trial), file, check)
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
	if site.truth_place.is_ready() {
		unlocked(&site.truth_place.repository())?;
	} else {
		bench.truth.restarted()?;
	}
	bench.truth.base_map.clone_from(&start.truth);
	known_list
		.iter()
		.try_for_each(|record| bench.replayed(record))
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
