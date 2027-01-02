use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::DirBuilder;
use std::io;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::thread::available_parallelism;

use capture::{LocalFuture, on_thread};
use proc::Session;
use tokio::sync::{OnceCell, Semaphore};
use trace::{Supervisor, probe};
use tree::WorktreeListing;
use ui::{Notice, prose};

use crate::check_end::Warning;
use crate::company::Company;
use crate::compiled_source::CompiledSource;
use crate::leased_folder::{LeasedFolder, lasting_parent};
use crate::message::message;
use crate::open_file::OpenFileShare;
use crate::opened::Opened;
use crate::private_folder::{CheckFolder, PrivateFolder};
use crate::project_file_share::ProjectFileShare;
use crate::ref_name::RefName;
use crate::relisting::{Relisting, Turn};
use crate::run_cut::RunCut;
use crate::slot_budget::SlotBudget;
use crate::unowned_change::UnownedChange;
use crate::workplace::{PlaceChoice, PlaceKind};
use crate::worktree_memory::WorktreeMemory;
use crate::{EngineHost, RunOption};

const OWNER_ONLY: u32 = 0o700;
pub const TARGET_RUNNER: &str = "target-runner";
const WATCH_FOLDER: &str = "watch";

pub(crate) struct CheckRun<'run> {
	pub check_count: usize,
	pub company: Company,
	pub compiled: RefCell<BTreeMap<String, CompiledSource>>,
	pub cut: &'run RunCut<'run>,
	pub disk: Relisting<WorktreeListing>,
	pub executing: Cell<usize>,
	pub folder: OnceCell<Arc<PrivateFolder>>,
	pub folder_count: Cell<usize>,
	pub folder_parent: PathBuf,
	pub host: &'run EngineHost<'run>,
	pub is_cache_told: Cell<bool>,
	pub kept_file_count: usize,
	pub lane_set: RefCell<BTreeSet<PathBuf>>,
	pub memory: WorktreeMemory,
	pub opened: &'run Opened,
	pub option: RunOption,
	pub permit: Semaphore,
	pub permit_count: usize,
	pub place: PlaceChoice,
	pub project_file: ProjectFileShare,
	pub ref_name: RefName<'run>,
	pub runner: Vec<String>,
	pub session: &'run Session<'run>,
	pub slot: SlotBudget,
	pub snapshot_company: Company,
	pub snapshot_listing: Relisting<WorktreeListing>,
	pub started_set: RefCell<BTreeSet<String>>,
	pub supervisor: OnceCell<Result<Arc<Supervisor>, String>>,
	pub trace_refusal: OnceCell<Option<String>>,
	pub turn: Rc<Turn>,
	pub unowned: RefCell<UnownedChange>,
	pub warned: RefCell<BTreeSet<String>>,
	pub warning_list: RefCell<Vec<String>>,
}

impl<'run> CheckRun<'run> {
	pub(crate) fn check_folder<'call>(
		&'call self,
		check: &'call str,
		link_list: &'call [PathBuf],
	) -> LocalFuture<'call, io::Result<CheckFolder>> {
		Box::pin(async move {
			let folder = Arc::clone(self.private_folder().await?);
			let number = self.folder_count.get().saturating_add(1);
			self.folder_count.set(number);
			let known = link_list.to_vec();
			let parent = self.lease_parent();
			let root = self.opened.workspace.root.clone();
			let name = check.to_owned();
			on_thread(move || {
				let lease = LeasedFolder::take(&parent, &root, &name)?;
				CheckFolder::create(folder.path(), number, &known, Arc::new(lease))
			})
			.await?
		})
	}

	pub(crate) const fn company(&self, kind: PlaceKind) -> &Company {
		match kind {
			PlaceKind::Snapshot => &self.snapshot_company,
			PlaceKind::StandIn | PlaceKind::Worktree => &self.company,
		}
	}

	pub(crate) fn finish(self) -> LocalFuture<'run, ()> {
		let folder = self.folder;
		let place = self.place;
		let supervisor = self.supervisor;
		Box::pin(async move {
			let _: Option<()> = on_thread(move || {
				drop(supervisor);
				drop(place);
				drop(folder);
			})
			.await
			.ok();
		})
	}

	pub(crate) fn lease_parent(&self) -> PathBuf {
		lasting_parent(&self.folder_parent)
	}

	pub(crate) fn new(
		cut: &'run RunCut<'run>,
		session: &'run Session<'run>,
		host: &'run EngineHost<'run>,
		opened: &'run Opened,
		option: RunOption,
		folder_parent: PathBuf,
		ref_name: RefName<'run>,
	) -> Self {
		let OpenFileShare {
			check_count,
			job_count,
			kept_file,
		} = OpenFileShare::of(
			host.file_limit,
			option.job_count.unwrap_or_else(processor_count),
			opened
				.check_list
				.iter()
				.any(|planned| planned.check.recorded),
		);
		let permit_count = permit_count(job_count);
		let turn = Rc::new(Turn::default());
		Self {
			check_count,
			company: Company::default(),
			compiled: RefCell::default(),
			cut,
			disk: Relisting::new(&turn),
			executing: Cell::new(0),
			folder: OnceCell::new(),
			folder_count: Cell::new(0),
			folder_parent,
			host,
			is_cache_told: Cell::new(false),
			kept_file_count: kept_file,
			lane_set: RefCell::default(),
			memory: WorktreeMemory::default(),
			opened,
			option,
			permit: Semaphore::new(permit_count),
			permit_count,
			place: PlaceChoice::default(),
			project_file: ProjectFileShare::default(),
			ref_name,
			runner: runner_word_list(host),
			session,
			slot: SlotBudget::new(&opened.workspace.cache.slot(), job_count, session.clock()),
			snapshot_company: Company::default(),
			snapshot_listing: Relisting::new(&turn),
			started_set: RefCell::default(),
			supervisor: OnceCell::new(),
			trace_refusal: OnceCell::new(),
			turn,
			unowned: RefCell::default(),
			warned: RefCell::default(),
			warning_list: RefCell::default(),
		}
	}

	pub(crate) fn private_folder(&self) -> LocalFuture<'_, io::Result<&Arc<PrivateFolder>>> {
		Box::pin(self.folder.get_or_try_init(async || {
			let parent = self.folder_parent.clone();
			on_thread(move || PrivateFolder::create(&parent).map(Arc::new)).await?
		}))
	}

	pub(crate) fn private_path(&self) -> Option<PathBuf> {
		self.folder.get().map(|folder| folder.path().to_path_buf())
	}

	pub(crate) fn supervisor(&self) -> LocalFuture<'_, Result<Arc<Supervisor>, String>> {
		let opened = self.supervisor.get_or_init(async || {
			let folder = self
				.private_folder()
				.await
				.map_err(|error| error.to_string())?
				.path()
				.join(WATCH_FOLDER);
			let kept_file_count = self.kept_file_count;
			on_thread(move || opened_supervisor(&folder, kept_file_count))
				.await
				.unwrap_or_else(|error| Err(error.to_string()))
		});
		Box::pin(async { opened.await.clone() })
	}

	pub(crate) fn tell_unowned(&self) {
		let message_list = self.unowned.borrow().message_list();
		for text in message_list {
			self.warn_once(&Warning::new(text));
		}
	}

	pub(crate) fn ticket(&self) -> u64 {
		self.turn.next()
	}

	pub(crate) fn trace_refusal(&self) -> LocalFuture<'_, Option<String>> {
		let known = self.trace_refusal.get_or_init(async || {
			on_thread(|| probe().err().map(|reason| reason.to_string()))
				.await
				.unwrap_or_else(|error| Some(error.to_string()))
		});
		Box::pin(async { known.await.clone() })
	}

	pub(crate) fn warn_cache(&self, error: &io::Error) {
		if !self.is_cache_told.replace(true) {
			self.warn_once(&Warning::unwritable(error));
		}
	}

	pub(crate) fn warn_once(&self, warning: &Warning) {
		if !self.warned.borrow_mut().insert(warning.message.clone()) {
			return;
		}
		self.warning_list.borrow_mut().push(warning.message.clone());
		let prose = prose!("{}", message(&warning.message));
		match &warning.help {
			Some(help) => {
				self.session
					.warn_with_help(None, prose, prose!("{}", message(help)));
			}
			None => self.session.warn(None, prose),
		}
	}

	pub(crate) fn warn_run(&self, notice: &Notice) {
		self.session.warn(None, notice.clone());
	}
}

fn opened_supervisor(folder: &Path, kept_file_count: usize) -> Result<Arc<Supervisor>, String> {
	probe().map_err(|reason| reason.to_string())?;
	DirBuilder::new()
		.mode(OWNER_ONLY)
		.create(folder)
		.and_then(|()| Supervisor::open(folder, kept_file_count))
		.map(Arc::new)
		.map_err(|error| error.to_string())
}

fn permit_count(job_count: u32) -> usize {
	usize::try_from(job_count)
		.unwrap_or(usize::MAX)
		.min(Semaphore::MAX_PERMITS)
}

fn processor_count() -> u32 {
	available_parallelism().map_or(1, |count| u32::try_from(count.get()).unwrap_or(u32::MAX))
}

fn runner_word_list(host: &EngineHost<'_>) -> Vec<String> {
	host.running
		.map_or_default(|program| vec![program.display().to_string(), TARGET_RUNNER.to_owned()])
}
