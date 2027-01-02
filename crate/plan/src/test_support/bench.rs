use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use clock::ManualClock;
use environment::{Caller, CheckEnvironment};
use jiff::Timestamp;
use once::{Key, KeyEncoder, Store};
use setting::{Check, FILE_NAME, Listing, Project, Stage, load_listed};
use tempfile::TempDir;
use trace::Trace;
use tree::{Entry, ObjectId, WorktreeListing, plain_tree};
use verdict::{Failure, VerdictStore};
use workspace::{
	BaseDefinition, BaseTree, CacheFolder, ListingSource, RepositoryFolder, SettingFile,
	ShellState, Target, View, Workspace,
};

use crate::planner::Planner;
use crate::test_support::disk::Disk;
use crate::test_support::outcome::outcome_list;
use crate::{CheckChoice, Plan, PlanOption, PlanState, PlannedCheck, RecordedOutcome, RecordedRun};

pub(crate) const NOW: Timestamp = Timestamp::constant(1_700_000_000, 0);

pub(crate) struct Bench {
	pub base: Option<BaseTree>,
	pub disk: Disk,
	pub environment: CheckEnvironment,
	pub folder: Arc<TempDir>,
	pub ignored_set: BTreeSet<PathBuf>,
	pub now: Timestamp,
	pub option: PlanOption,
	pub records: bool,
	pub shell: ShellState,
	pub shell_changed: bool,
	pub store: VerdictStore,
	pub target: Target,
	pub untracked_set: BTreeSet<PathBuf>,
}

impl Bench {
	pub(crate) fn as_base(&mut self) {
		let workspace = self.workspace();
		self.base = Some(BaseTree {
			commit: ObjectId::of_blob(tree::ObjectFormat::Sha1, b"base"),
			definition: BaseDefinition::Changed(
				workspace
					.project
					.check_list
					.iter()
					.map(|check| (check.name.clone(), check.definition()))
					.collect(),
			),
			name: "main".to_owned(),
			path_set_map: workspace
				.project
				.check_list
				.iter()
				.filter_map(|check| Some((check.name.clone(), check.file.path_set.clone()?)))
				.collect(),
			tree: workspace.listing.tree,
		});
	}

	pub(crate) fn beside(&self, folder: &str) -> Self {
		let root = self.folder.path().canonicalize().unwrap().join(folder);
		fs::create_dir_all(&root).unwrap();
		Self {
			base: self.base.clone(),
			disk: Disk { root },
			environment: self.environment.clone(),
			folder: Arc::clone(&self.folder),
			ignored_set: self.ignored_set.clone(),
			now: self.now,
			option: self.option.clone(),
			records: self.records,
			shell: self.shell.clone(),
			shell_changed: self.shell_changed,
			store: self.store.clone(),
			target: self.target.clone(),
			untracked_set: self.untracked_set.clone(),
		}
	}

	pub(crate) fn fail(&self, name: &str) {
		let plan = self.plan();
		for planned in plan
			.check_list
			.iter()
			.filter(|found| found.check.name == name)
		{
			if let PlanState::Ready(ready) = &planned.state {
				self.record(planned, RecordedOutcome::Failed);
				let mut memory = self.store.memory(&ready.identity, ready.age_limit).unwrap();
				for unit in &ready.run_list {
					memory.keep_failure(&unit.key, &Failure::default()).unwrap();
				}
				self.store
					.keep_run(&ready.work, &ready.record, self.now)
					.unwrap();
				ready.outside.begin(&self.store, self.now).unwrap();
			}
		}
	}

	pub(crate) fn ignore(&mut self, name: &str, text: &str) {
		self.disk.write(name, text);
		let _: bool = self.ignored_set.insert(PathBuf::from(name));
	}

	pub(crate) fn listing(&self) -> WorktreeListing {
		let whole = plain_tree(&self.disk.root).unwrap();
		let entry_list: Vec<(PathBuf, Entry)> = whole
			.iter()
			.filter(|(path, _)| !self.ignored_set.contains(*path))
			.map(|(path, entry)| (path.to_path_buf(), *entry))
			.collect();
		WorktreeListing::new(
			tree::Tree::from_entry_list(entry_list),
			self.untracked_set.clone(),
		)
	}

	pub(crate) fn new(setting: &str, file_list: &[(&str, &str)]) -> Self {
		let folder = Arc::new(TempDir::new().unwrap());
		let top = folder.path().canonicalize().unwrap();
		let store = Store::open_with_clock(&top.join("cache"), Arc::new(ManualClock::at(NOW)));
		let disk = Disk {
			root: top.join("work"),
		};
		fs::create_dir_all(&disk.root).unwrap();
		disk.write(FILE_NAME, setting);
		for (name, text) in file_list {
			disk.write(name, text);
		}
		Self {
			base: None,
			disk,
			environment: CheckEnvironment::default(),
			folder,
			ignored_set: BTreeSet::new(),
			now: NOW,
			option: PlanOption {
				choice: CheckChoice::Every,
				force: false,
				full: false,
				name_list: Vec::new(),
				offline: false,
				path_list: Vec::new(),
				skip_list: Vec::new(),
				stage: Stage::Manual,
			},
			records: true,
			shell: ShellState::None,
			shell_changed: false,
			store: VerdictStore::new(store),
			target: Target::Worktree,
			untracked_set: BTreeSet::new(),
		}
	}

	pub(crate) fn outcome(&self) -> Vec<String> {
		outcome_list(&self.plan())
	}

	pub(crate) fn pass(&self) {
		let plan = self.plan();
		for planned in &plan.check_list {
			if let PlanState::Ready(ready) = &planned.state {
				ready.outside.begin(&self.store, self.now).unwrap();
				ready.outside.settle(&self.store, self.now).unwrap();
				if ready.run_list.is_empty() {
					continue;
				}
				self.record(planned, RecordedOutcome::Passed);
				let key_list: Vec<Key> = ready.run_list.iter().map(|unit| unit.key).collect();
				self.store
					.memory(&ready.identity, ready.age_limit)
					.unwrap()
					.keep_pass(&key_list, self.now)
					.unwrap();
				let mut record = ready.record.clone();
				record.passed = true;
				self.store.keep_run(&ready.work, &record, self.now).unwrap();
			}
		}
	}

	pub(crate) fn plan(&self) -> Plan {
		self.try_plan().unwrap()
	}

	pub(crate) fn plan_of(&self, workspace: &Workspace) -> io::Result<Plan> {
		let environment = |_: &Check| Ok(self.environment.clone());
		Planner::new(workspace, &self.option, &self.store, self.now, &environment)?.plan()
	}

	fn project(&self, listing: &WorktreeListing) -> Project {
		let path_list: Vec<&Path> = listing.tree.iter().map(|(path, _)| path).collect();
		let read = |path: &Path| fs::read(self.disk.root.join(path)).ok();
		load_listed(
			Path::new(FILE_NAME),
			&|path| Ok(read(path).map(|content| String::from_utf8(content).unwrap())),
			&Listing {
				path_list: &path_list,
				read_list: &|wanted| wanted.iter().map(|path| read(path)).collect(),
			},
		)
		.unwrap()
	}

	fn record(&self, planned: &PlannedCheck, outcome: RecordedOutcome) {
		if !self.records || !planned.check.recorded {
			return;
		}
		let listing = self.listing();
		drop(
			planned
				.keep_recorded(&RecordedRun {
					copied_list: &[],
					counts_whole_tree: planned.check.counted.is_none(),
					now: self.now,
					outcome,
					run_folder_list: &[],
					started: Timestamp::constant(4_000_000_000, 0),
					store: &self.store,
					trace: &Trace::default(),
					view: &self.view(&listing),
				})
				.unwrap(),
		);
	}

	pub(crate) fn setting(&self, text: &str) {
		self.disk.write(FILE_NAME, text);
	}

	pub(crate) fn try_plan(&self) -> io::Result<Plan> {
		self.plan_of(&self.workspace())
	}

	pub(crate) fn untrack(&mut self, name: &str) {
		let _: bool = self.untracked_set.insert(PathBuf::from(name));
	}

	pub(crate) fn view<'view>(&'view self, listing: &'view WorktreeListing) -> View<'view> {
		View {
			git: None,
			is_disk: true,
			listing,
			place: &self.disk.root,
			worktree: &self.disk.root,
		}
	}

	pub(crate) fn workspace(&self) -> Workspace {
		let listing = self.listing();
		let top = self.folder.path().canonicalize().unwrap();
		Workspace {
			base: self.base.clone(),
			cache: CacheFolder::new(top.join("cache")),
			caller: Caller::default(),
			disk_at_start: OnceLock::new(),
			git: None,
			head: None,
			is_default_branch: false,
			is_strict: false,
			project: self.project(&listing),
			listing,
			listing_source: ListingSource::default(),
			repository: RepositoryFolder {
				id: KeyEncoder::new("repository", 1).key(),
				path: top.join("cache/repository"),
				snapshot: top.join("cache/snapshot"),
			},
			root: self.disk.root.clone(),
			setting: SettingFile::default(),
			shell: self.shell.clone(),
			shell_changed: self.shell_changed,
			target: self.target.clone(),
			tree_id: None,
			warning_list: Vec::new(),
		}
	}
}
