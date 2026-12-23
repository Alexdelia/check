use capture::{LocalFuture, StepRunner};

use crate::binary_key::{KeyMaker, setting_key};
use crate::coverage_verdict::{CoverageJudge, CoverageVerdict};
use crate::failure_finding::ProjectFolder;
use crate::failure_list::failure_list;
use crate::finished_report::{ReportPart, finished_report};
use crate::input_digest::InputDigest;
use crate::instrumentation::instrumented_env;
use crate::llvm_tool::LlvmTool;
use crate::object_hash_map::{ObjectHashMap, object_hash_map};
use crate::profile_store::{ProfileMap, record_note, stored_profile_map};
use crate::selection::{Choice, choice_list};
use crate::test_build::{TestBuild, build, build_env};
use crate::test_end::Halted;
use crate::test_execution::{TestExecution, execute};
use crate::toolbox::{EnvMap, Toolbox};
use crate::workspace::Workspace;
use crate::workspace_read::{read_metadata, read_workspace};
use crate::{TestEnd, TestMemory, TestProgress, TestReport, TestRequest};

struct TestRun<'run> {
	memory: &'run dyn TestMemory,
	progress: &'run dyn Fn(TestProgress),
	request: &'run TestRequest<'run>,
	toolbox: Toolbox<'run>,
}

struct Prepared<'run> {
	build: &'run TestBuild,
	choice_list: Vec<Choice<'run>>,
	hash_map: &'run ObjectHashMap,
	metadata: Option<Vec<u8>>,
	tool: Option<LlvmTool>,
	workspace: &'run Workspace,
}

#[derive(Default)]
struct Stored {
	note_list: Vec<String>,
	profile_map: ProfileMap,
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
				&build_env(self.request.slot, instrumentation),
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
				memory: self.memory,
				tool,
				toolbox: &self.toolbox,
			}
			.judge(&prepared.choice_list, &stored.profile_map)
			.await
			.map(Some)
		})
	}

	fn execute<'run>(
		&'run self,
		prepared: &'run Prepared<'run>,
		selected_list: &'run [&'run Choice<'run>],
	) -> LocalFuture<'run, Halted<Option<TestExecution>>> {
		Box::pin(async move {
			if selected_list.is_empty() {
				return Ok(None);
			}
			let read = match prepared.metadata.clone() {
				Some(metadata) => metadata,
				None => read_metadata(&self.toolbox).await?,
			};
			execute(
				&self.toolbox,
				prepared.build,
				&read,
				selected_list,
				self.progress,
			)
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
			let execution = self.execute(&prepared, &selected_list).await?;
			let stored = self
				.store(&prepared, execution.as_ref(), &selected_list)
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
			}))
		})
	}

	fn report(&self) -> LocalFuture<'_, Halted<TestReport>> {
		Box::pin(async move {
			let (workspace, metadata) = read_workspace(&self.toolbox, self.memory).await?;
			let build = self.build(&workspace).await?;
			let tool = self
				.request
				.coverage
				.map(|_| {
					LlvmTool::find(self.request, build.binary_list.library_directory.as_deref())
				})
				.transpose()?;
			let hash_map = object_hash_map(&build.binary_list.object_list(), self.memory).await?;
			let maker = KeyMaker {
				binary_list: &build.binary_list,
				hash_map: &hash_map,
				input: InputDigest::read(self.request, &workspace),
				request: self.request,
				setting: setting_key(self.request),
				workspace: &workspace,
			};
			let choice_list = choice_list(&maker, self.memory)?;
			self.judge(Prepared {
				build: &build,
				choice_list,
				hash_map: &hash_map,
				metadata,
				tool,
				workspace: &workspace,
			})
			.await
		})
	}

	fn store<'run>(
		&'run self,
		prepared: &'run Prepared<'run>,
		execution: Option<&'run TestExecution>,
		selected_list: &'run [&'run Choice<'run>],
	) -> LocalFuture<'run, Halted<Stored>> {
		Box::pin(async move {
			let Some(done) = execution else {
				return Ok(Stored::default());
			};
			let passed_list: Vec<&Choice<'_>> = selected_list
				.iter()
				.copied()
				.filter(|choice| done.has_passed(choice))
				.collect();
			if let Some(tool) = prepared.tool.as_ref() {
				let (profile_map, note_list) =
					stored_profile_map(&self.toolbox, tool, self.memory, &passed_list).await?;
				return Ok(Stored {
					note_list,
					profile_map,
				});
			}
			Ok(Stored {
				note_list: passed_list
					.iter()
					.filter_map(|choice| record_note(self.memory.record(&choice.key, None)))
					.collect(),
				profile_map: ProfileMap::new(),
			})
		})
	}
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
