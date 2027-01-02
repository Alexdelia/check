use std::fs;
use std::path::PathBuf;

use capture::{LocalFuture, StepRunner};
use futures::FutureExt as _;
use futures::future::join;

use crate::binary_flow::{BinaryFlow, stored_as_they_end};
use crate::binary_key::{KeyMaker, setting_key};
use crate::compiled_source::compiled_source_set;
use crate::coverage_verdict::{CoverageJudge, CoverageVerdict};
use crate::disk_input::DiskInput;
use crate::failure_cause::FailureCauseMap;
use crate::failure_finding::ProjectFolder;
use crate::failure_list::{failed_test_list, failure_list};
use crate::finished_report::{ReportPart, finished_report};
use crate::input_digest::{InputDigest, InputSource};
use crate::instrumentation::instrumented_env;
use crate::llvm_tool::LlvmTool;
use crate::object_hash_map::{ObjectHashMap, object_hash_map};
use crate::selection::{Choice, choice_list};
use crate::storage::{Storage, Stored};
use crate::target_preparation::{mark_start, prepare_target, settle_target};
use crate::test_build::{TestBuild, build, build_env};
use crate::test_end::Halted;
use crate::test_execution::{TestExecution, execute};
use crate::toolbox::{EnvMap, Toolbox};
use crate::workspace::Workspace;
use crate::workspace_read::{read_metadata, read_workspace};
use crate::{KeyedPlace, TestEnd, TestMemory, TestProgress, TestReport, TestRequest};

struct TestRun<'run> {
	memory: &'run dyn TestMemory,
	progress: &'run dyn Fn(TestProgress),
	request: &'run TestRequest<'run>,
	toolbox: Toolbox<'run>,
}

struct Prepared<'run> {
	build: &'run TestBuild,
	choice_list: Vec<Choice<'run>>,
	disk: &'run DiskInput,
	hash_map: &'run ObjectHashMap,
	input_list: &'run [PathBuf],
	metadata: Option<Vec<u8>>,
	tool: Option<LlvmTool>,
	unkeyed_input_list: Vec<PathBuf>,
	workspace: &'run Workspace,
}

impl TestRun<'_> {
	fn build<'run>(&'run self, workspace: &'run Workspace) -> LocalFuture<'run, Halted<TestBuild>> {
		Box::pin(async move {
			let instrumentation = if self.request.coverage.is_some() {
				instrumented_env(self.request, workspace)?
			} else {
				EnvMap::new()
			};
			build(
				&self.toolbox,
				&build_env(self.request.slot_count(), instrumentation),
			)
			.await
		})
	}

	fn coverage<'run>(
		&'run self,
		prepared: &'run Prepared<'run>,
		stored: &'run Stored,
		folder: ProjectFolder<'run>,
	) -> LocalFuture<'run, Halted<Option<CoverageVerdict>>> {
		Box::pin(async move {
			let Some((floor, tool)) = self.request.coverage.zip(prepared.tool.as_ref()) else {
				return Ok(None);
			};
			CoverageJudge {
				floor,
				folder,
				hash_map: prepared.hash_map,
				is_kept: stored.is_kept,
				memory: self.memory,
				tool,
				toolbox: &self.toolbox,
			}
			.judge(&prepared.choice_list, &stored.profile_map)
			.await
			.map(Some)
		})
	}

	fn execute<'run, 'choice>(
		&'run self,
		prepared: &'run Prepared<'run>,
		flow: &'run BinaryFlow<'choice>,
	) -> LocalFuture<'run, Halted<Option<TestExecution>>>
	where
		'choice: 'run,
	{
		Box::pin(async move {
			if flow.selected_list.is_empty() {
				return Ok(None);
			}
			let read = match prepared.metadata.clone() {
				Some(metadata) => metadata,
				None => read_metadata(&self.toolbox).await?,
			};
			execute(&self.toolbox, prepared.build, &read, flow, self.progress)
				.await
				.map(Some)
		})
	}

	fn judge<'run>(&'run self, prepared: Prepared<'run>) -> LocalFuture<'run, Halted<TestReport>> {
		Box::pin(async move {
			let selected_list: Vec<&Choice<'_>> = prepared
				.choice_list
				.iter()
				.filter(|choice| choice.is_selected())
				.collect();
			let folder = ProjectFolder {
				root: self.request.root,
				workspace: &prepared.workspace.root,
			};
			let storage = Storage {
				unkeyed_input_list: &prepared.unkeyed_input_list,
				memory: self.memory,
				disk: prepared.disk,
				input_list: prepared.input_list,
				tool: prepared.tool.as_ref(),
				toolbox: &self.toolbox,
			};
			let (flow, arrived) = BinaryFlow::new(&selected_list, self.request);
			let (executed, known) = join(
				self.execute(&prepared, &flow).inspect(|_| flow.close()),
				stored_as_they_end(&storage, arrived),
			)
			.await;
			let execution = executed.map_err(|end| unfinished(*end, &flow, folder))?;
			let stored = storage
				.store(execution.as_ref(), &selected_list, known)
				.await?;
			let has_passed = execution.as_ref().is_none_or(|done| done.passed);
			let coverage = if has_passed {
				self.coverage(&prepared, &stored, folder).await?
			} else {
				None
			};
			Ok(finished_report(&ReportPart {
				built_set: &prepared.build.built_set,
				choice_list: &prepared.choice_list,
				coverage: coverage.as_ref(),
				execution: execution.as_ref(),
				failure_list: execution
					.as_ref()
					.map_or_else(Vec::new, |done| failure_list(done, &selected_list, folder)),
				note_list: &stored.note_list,
				unkeyed_input_list: &prepared.unkeyed_input_list,
			}))
		})
	}

	fn report(&self) -> LocalFuture<'_, Halted<TestReport>> {
		Box::pin(async move {
			let started = mark_start(self.request)?;
			let disk = DiskInput::read(self.request, self.memory).await;
			let (workspace, metadata) = read_workspace(&self.toolbox, self.memory, &disk).await?;
			prepare_target(&self.toolbox, &workspace, &disk, started).await?;
			let build = self.build(&workspace).await?;
			settle_target(self.request)?;
			let tool = llvm_tool(self.request, &build)?;
			let hash_map = object_hash_map(&build.binary_list.object_list(), self.memory).await?;
			let root = fs::canonicalize(self.request.root)
				.unwrap_or_else(|_| self.request.root.to_path_buf());
			let compiled_set =
				compiled_source_set(&build.cargo_log, &workspace, self.request.target_dir);
			let maker = KeyMaker {
				binary_list: &build.binary_list,
				hash_map: &hash_map,
				input: InputDigest::read(&InputSource {
					compiled_set: &compiled_set,
					disk: &disk,
					request: self.request,
					root: &root,
					workspace: &workspace,
				}),
				request: self.request,
				setting: setting_key(self.request),
				workspace: &workspace,
			};
			let choice_list = choice_list(&maker, self.memory)?;
			self.judge(Prepared {
				build: &build,
				choice_list,
				disk: &disk,
				hash_map: &hash_map,
				unkeyed_input_list: KeyedPlace {
					input: self.request.input,
					outside_list: self.request.outside_list,
					root: &root,
					tree: self.request.tree,
				}
				.unkeyed_input_list(&compiled_set),
				input_list: &maker.input.path_list,
				metadata,
				tool,
				workspace: &workspace,
			})
			.await
		})
	}
}

fn llvm_tool(request: &TestRequest<'_>, build: &TestBuild) -> Halted<Option<LlvmTool>> {
	request
		.coverage
		.map(|_| LlvmTool::find(request, build.binary_list.library_directory.as_deref()))
		.transpose()
}

fn unfinished(end: TestEnd, flow: &BinaryFlow<'_>, folder: ProjectFolder<'_>) -> Box<TestEnd> {
	let log = flow.log.borrow();
	let cause_map = FailureCauseMap::default();
	let finding_list = failed_test_list(&log, &cause_map, flow.selected_list, folder);
	Box::new(end.with_finding_list(finding_list))
}

pub fn run_test<'run>(
	request: &'run TestRequest<'run>,
	step: &'run dyn StepRunner,
	memory: &'run dyn TestMemory,
	progress: &'run dyn Fn(TestProgress),
) -> LocalFuture<'run, TestEnd> {
	let run = TestRun {
		memory,
		progress,
		request,
		toolbox: Toolbox::new(request, step),
	};
	Box::pin(async move { run.report().await.map_or_else(|end| *end, TestEnd::Judged) })
}
