use std::ffi::OsStr;
use std::fs;
use std::io;
use std::time::SystemTime;

use capture::LocalFuture;

use crate::cargo_clean::{ProfileFolder, profile_folder_list};
use crate::disk_input::DiskInput;
use crate::instrumentation::INSTRUMENTATION_FLAG;
use crate::test_end::{Halted, TestEnd, broken};
use crate::toolbox::{EnvMap, ToolCall, Toolbox};
use crate::workspace::Workspace;
use crate::workspace_read::workspace_argument_list;
use crate::{StaleGuard, TestRequest};

const START_MARK: &str = "start";

pub(crate) fn mark_start(request: &TestRequest<'_>) -> Halted<SystemTime> {
	let mark = request.scratch.join(START_MARK);
	fs::write(&mark, [])
		.and_then(|()| fs::metadata(&mark)?.modified())
		.map_err(|error| unprepared(&error))
}

pub(crate) fn prepare_target<'run>(
	toolbox: &'run Toolbox<'run>,
	workspace: &'run Workspace,
	disk: &'run DiskInput,
	started: SystemTime,
) -> LocalFuture<'run, Halted<()>> {
	Box::pin(async move {
		let request = toolbox.request;
		let guard = StaleGuard::new(request.target_dir)
			.with_setting(request.coverage.map_or("", |_| INSTRUMENTATION_FLAG));
		let input_map = disk.id_map();
		let is_stale = guard
			.is_stale(&input_map, request.root)
			.map_err(|error| unprepared(&error))?;
		let folder_list = if is_stale || request.force {
			profile_folder_list(request.target_dir).map_err(|error| unprepared(&error))?
		} else {
			Vec::new()
		};
		for folder in &folder_list {
			clean(toolbox, workspace, folder).await?;
		}
		guard
			.keep(&input_map, started)
			.map_err(|error| unprepared(&error))
	})
}

pub(crate) fn settle_target(request: &TestRequest<'_>) -> Halted<()> {
	StaleGuard::new(request.target_dir)
		.settle(request.root)
		.map_err(|error| unprepared(&error))
}

fn clean<'run>(
	toolbox: &'run Toolbox<'run>,
	workspace: &'run Workspace,
	folder: &'run ProfileFolder,
) -> LocalFuture<'run, Halted<()>> {
	Box::pin(async move {
		let request = toolbox.request;
		let member_list: Vec<String> = workspace
			.package_list
			.iter()
			.map(|package| package.name.clone())
			.collect();
		let mut argument_list = folder.clean_argument_list(request.target_dir, &member_list);
		argument_list.extend(workspace_argument_list(request));
		let captured = toolbox
			.run(ToolCall {
				argument_list,
				env: &EnvMap::new(),
				help: "",
				label: "clean",
				line: None,
				program: OsStr::new("cargo"),
			})
			.await?;
		if captured.passed() {
			return Ok(());
		}
		fs::remove_dir_all(&folder.path).map_err(|error| unprepared(&error))
	})
}

fn unprepared(error: &io::Error) -> Box<TestEnd> {
	broken(format!("cannot prepare the target folder: {error}"), "")
}
