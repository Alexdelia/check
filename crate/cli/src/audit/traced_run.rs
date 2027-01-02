use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::LocalFuture;
use cli_core::once::Store;
use engine::TARGET_RUNNER;
use finding::ProjectFile;
use jiff::Timestamp;
use judge::{
	CommandRequest, StoredTestMemory, SuiteOrder, TestRuleRequest, judge_command, judge_test_rule,
};
use plan::ReadyCheck;
use rewrite::{Companion, FormatRequest, Reader, judge_format};
use setting::{Check, Kind, TestRule, ToolCommand, ToolFormat};
use tokio::sync::Semaphore;
use trace::Supervisor;
use tree::Tree;
use verdict::{Judgment, Subject, VerdictStore};

use super::audit_folder::AuditFolder;
use super::traced_step::TracedStep;
use crate::process_host::ProcessHost;

const PERMIT_COUNT: usize = 1;

#[derive(Debug)]
pub(crate) struct TracedRun<'run> {
	pub check: &'run Check,
	pub env_list: Vec<(OsString, OsString)>,
	pub folder: &'run AuditFolder,
	pub host: &'run ProcessHost,
	pub now: Timestamp,
	pub ready: &'run ReadyCheck,
	pub root: &'run Path,
	pub tree: &'run Tree,
}

impl TracedRun<'_> {
	fn command<'call>(
		&'call self,
		command: &'call ToolCommand,
		step: &'call TracedStep<'call>,
	) -> LocalFuture<'call, Judgment> {
		Box::pin(async move {
			judge_command(&CommandRequest {
				check: self.check,
				command,
				env_list: &self.env_list,
				permit: &Semaphore::new(PERMIT_COUNT),
				permit_count: PERMIT_COUNT,
				progress: &|_| {},
				project_file: &{
					let tree = self.tree.clone();
					ProjectFile::new(move || {
						tree.iter().map(|(path, _)| path.to_path_buf()).collect()
					})
				},
				root: self.root,
				scratch: self.folder.scratch(),
				settled: &|_| {},
				step,
				subject_list: &self.subject_list(),
			})
			.await
		})
	}

	fn companion_list(&self, format: &ToolFormat) -> Vec<Companion> {
		let subject_list = self.subject_list();
		let subject_set: BTreeSet<&Path> = subject_list.iter().filter_map(Subject::path).collect();
		let folder_set: BTreeSet<&Path> = subject_set
			.iter()
			.flat_map(|path| path.ancestors().skip(1))
			.collect();
		folder_set
			.iter()
			.flat_map(|folder| {
				format
					.config_name_list
					.iter()
					.map(move |name| folder.join(name))
			})
			.chain(format.config_path_list.iter().map(PathBuf::from))
			.chain(self.ready.input_set.iter().cloned())
			.filter(|path| self.tree.contains(path) && !subject_set.contains(path.as_path()))
			.collect::<BTreeSet<_>>()
			.into_iter()
			.map(|path| Companion::found(self.root, path))
			.collect()
	}

	fn format<'call>(
		&'call self,
		format: &'call ToolFormat,
		step: &'call TracedStep<'call>,
	) -> LocalFuture<'call, Judgment> {
		Box::pin(async move {
			let place = self.root.to_path_buf();
			let reader: Reader = Arc::new(move |path: &Path| fs::read(place.join(path)).map(Some));
			judge_format(&FormatRequest {
				check: self.check,
				companion_list: &self.companion_list(format),
				env_list: &self.env_list,
				format,
				permit: &Semaphore::new(PERMIT_COUNT),
				permit_count: PERMIT_COUNT,
				progress: &|_| {},
				reader: &reader,
				root: self.root,
				scratch: self.folder.scratch(),
				settled: &|_| {},
				step,
				subject_list: &self.subject_list(),
			})
			.await
			.judgment
		})
	}

	pub(crate) fn judged<'call>(
		&'call self,
		step: &'call TracedStep<'call>,
	) -> LocalFuture<'call, io::Result<Option<Judgment>>> {
		Box::pin(async move {
			Ok(match &self.check.kind {
				Kind::Command(command) => Some(self.command(command, step).await),
				Kind::Format(format) => Some(self.format(format, step).await),
				Kind::Policy(_) => None,
				Kind::Test(rule) => Some(self.test(rule, step).await?),
			})
		})
	}

	pub(crate) const fn step<'call>(
		&'call self,
		supervisor: &'call Supervisor,
	) -> TracedStep<'call> {
		TracedStep {
			capture: self.host.capture,
			error: RefCell::new(None),
			read_list: RefCell::new(Vec::new()),
			root: self.root,
			supervisor,
			tree: self.tree,
		}
	}

	fn subject_list(&self) -> Vec<Subject> {
		self.ready
			.run_list
			.iter()
			.map(|unit| unit.subject.clone())
			.collect()
	}

	fn test<'call>(
		&'call self,
		rule: &'call TestRule,
		step: &'call TracedStep<'call>,
	) -> LocalFuture<'call, io::Result<Judgment>> {
		Box::pin(async move {
			let store = Store::open(&self.folder.root().join("store"));
			let memory = VerdictStore::new(store.clone()).memory(&self.ready.identity, None)?;
			let runner: Vec<String> = self
				.host
				.running
				.iter()
				.flat_map(|program| [program.display().to_string(), TARGET_RUNNER.to_owned()])
				.collect();
			Ok(judge_test_rule(&TestRuleRequest {
				check: self.check,
				env_list: &self.env_list,
				environment: "",
				force: true,
				identity: self.ready.identity,
				is_stopped: &|| false,
				memory: &StoredTestMemory {
					memory: RefCell::new(memory),
					now: self.now,
					profile: self.folder.root().join("profile"),
					store,
				},
				order: SuiteOrder::default(),
				progress: &|_| {},
				root: self.root,
				rule,
				runner: &runner,
				scratch: self.folder.scratch(),
				settled: &|_| {},
				slot: &|| 1,
				step,
				target_dir: self.folder.target(),
				tree: self.tree,
			})
			.await)
		})
	}
}
