use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::asker::Asker;
use crate::bench::Bench;
use crate::git::Git;
use crate::git_lock::unlocked;
use crate::hand_edit::HandEdit;
use crate::mirror::Mirror;
use crate::place::{EnvironmentMap, Place, removed};
use crate::plan::Plan;
use crate::project::{Project, prepared};
use crate::runner::Runner;
use crate::start_count::StartCount;
use crate::trouble::{Attempt, OnDisk as _};
use crate::truth::{PlainMap, Truth};
use crate::undo_stack::UndoStack;
use crate::walk::Walk;
use crate::write_access::writable;

const FIRST_TYPICAL_MS: u64 = 1000;

pub(crate) struct Site<'run> {
	pub check_place: Place,
	pub check_program: PathBuf,
	pub fresh_place: Place,
	pub plan: &'run Plan,
	pub record_folder: PathBuf,
	pub runner: Runner<'run>,
	pub source_folder: String,
	pub start_count: StartCount,
	pub truth_place: Place,
}

pub(crate) struct Ground<'run> {
	pub environment: &'run EnvironmentMap,
	pub plan: &'run Plan,
	pub runner: Runner<'run>,
	pub source_folder: &'run Path,
}

impl Ground<'_> {
	pub(crate) fn place(&self, root: PathBuf) -> Place {
		Place::new(root, self.environment, &self.plan.environment, &[])
	}
}

impl<'run> Site<'run> {
	pub(crate) fn bench<'site>(
		&'site self,
		project: &'site Project,
		hand_edit_list: &'site [HandEdit],
		seed: u64,
	) -> Bench<'site> {
		let git = self.git(&self.check_place);
		Bench {
			asker: Asker {
				check: &self.check_program,
				git,
				plan: self.plan,
				start_count: &self.start_count,
			},
			flaky_set: BTreeSet::new(),
			head_map: PlainMap::new(),
			open_folder: None,
			record_folder: self.record_folder.clone(),
			trouble_list: Vec::new(),
			truth: Truth {
				base_map: PlainMap::new(),
				commit: None,
				fresh: self.git(&self.fresh_place),
				git: self.git(&self.truth_place),
				ignored_list: self
					.plan
					.ignored
					.iter()
					.map(|input| input.path.clone())
					.collect(),
				is_stale: false,
				mirror: Mirror::new(),
				plan: self.plan,
				source: &self.source_folder,
				trouble_list: Vec::new(),
				variant: None,
			},
			typical_ms: FIRST_TYPICAL_MS,
			unsteady_set: BTreeSet::new(),
			walk: Walk {
				commit_list: &project.commit_list,
				git,
				hand_edit_list,
				is_edited_during: false,
				plan: self.plan,
				position: 0,
				red_count: 0,
				seed,
				undo_stack: UndoStack::default(),
			},
		}
	}

	pub(crate) fn emptied(&self, first_commit: &str) -> Attempt<()> {
		for name in [".cache/check", ".local/state/check"] {
			removed(&self.check_place.home().join(name))?;
		}
		self.reset(first_commit)
	}

	const fn git<'site>(&'site self, place: &'site Place) -> Git<'site> {
		Git {
			place,
			runner: self.runner,
		}
	}

	pub(crate) fn made(&self) -> Attempt<()> {
		let git = self.git(&self.check_place);
		prepared(&git, self.plan, &self.source_folder)?;
		self.start_count.opened()?;
		let call = self
			.check_place
			.call(&self.check_program)
			.argument_list(["hook", "install"]);
		drop(self.runner.must(&call)?);
		prepared(&self.git(&self.truth_place), self.plan, &self.source_folder)
	}

	pub(crate) fn new(root: &Path, check: &Path, ground: &Ground<'run>) -> Attempt<Self> {
		let check_root = root.join("check");
		let shim_folder = root.join("start");
		let log = check_root.join("home/.cache/campaign/start");
		let start_count = StartCount::new(log);
		let mut program_folder_list = Vec::new();
		let search_path = ground
			.environment
			.get(OsStr::new("PATH"))
			.cloned()
			.unwrap_or_default();
		if !ground.plan.count.is_empty() {
			start_count.written(&shim_folder, &ground.plan.count, &search_path)?;
			program_folder_list.push(shim_folder);
		}
		program_folder_list.extend(check.parent().map(Path::to_path_buf));
		let place = |name: &str, folder_list: &[PathBuf]| {
			Place::new(
				root.join(name),
				ground.environment,
				&ground.plan.environment,
				folder_list,
			)
		};
		Ok(Self {
			check_place: place("check", &program_folder_list),
			check_program: check.to_path_buf(),
			fresh_place: place("fresh", &[]),
			plan: ground.plan,
			record_folder: root.join("record"),
			runner: ground.runner,
			source_folder: ground.source_folder.display().to_string(),
			start_count,
			truth_place: place("truth", &[]),
		})
	}

	pub(crate) fn reset(&self, first_commit: &str) -> Attempt<()> {
		let git = self.git(&self.check_place);
		let base = self.check_place.repository();
		unlocked(&base)?;
		writable(&git)?;
		git.run(&["checkout", "--quiet", "--force", "-B", "work", first_commit])?;
		git.run(&["clean", "--force", "-d", "--quiet"])?;
		git.run(&["stash", "clear"])?;
		for input in &self.plan.ignored {
			let path = base.join(&input.path);
			fs::write(&path, &input.text).at("write", &path)?;
		}
		Ok(())
	}
}
