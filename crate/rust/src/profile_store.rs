use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use capture::LocalFuture;
use futures::{StreamExt as _, TryStreamExt as _, stream};
use once::Key;

use crate::TestMemory;
use crate::llvm_tool::{LlvmTool, TOOL_HELP};
use crate::selection::Choice;
use crate::target_runner::binary_folder;
use crate::test_end::{Halted, broken, output_text};
use crate::test_execution::profile_folder;
use crate::toolbox::{EnvMap, ToolCall, Toolbox};

const RAW_EXTENSION: &str = "profraw";

pub(crate) type ProfileMap = BTreeMap<Key, PathBuf>;

pub(crate) fn stored_profile_map<'run>(
	toolbox: &'run Toolbox<'run>,
	tool: &'run LlvmTool,
	memory: &'run dyn TestMemory,
	passed_list: &'run [&'run Choice<'run>],
) -> LocalFuture<'run, Halted<(ProfileMap, Vec<String>)>> {
	Box::pin(async move {
		let width = usize::try_from(toolbox.request.slot.max(1)).unwrap_or(1);
		let merged_list: Vec<(Key, PathBuf)> = stream::iter(passed_list)
			.map(|choice| merged_binary(toolbox, tool, choice))
			.buffer_unordered(width)
			.try_collect()
			.await?;
		let note_list = merged_list
			.iter()
			.filter_map(|merged| record_note(memory.record(&merged.0, Some(&merged.1))))
			.collect();
		Ok((merged_list.into_iter().collect(), note_list))
	})
}

pub(crate) fn merge<'run>(
	toolbox: &'run Toolbox<'run>,
	tool: &'run LlvmTool,
	source_list: &'run [PathBuf],
	merged: &'run Path,
) -> LocalFuture<'run, Halted<()>> {
	Box::pin(async move {
		let captured = toolbox
			.run(ToolCall {
				argument_list: ["merge", "-sparse"]
					.map(OsString::from)
					.into_iter()
					.chain(source_list.iter().map(OsString::from))
					.chain(["-o".into(), merged.into()])
					.collect(),
				env: &EnvMap::new(),
				help: TOOL_HELP,
				label: "merge coverage",
				line: None,
				program: tool.profdata.as_os_str(),
			})
			.await?;
		if captured.passed() {
			Ok(())
		} else {
			Err(broken(
				"llvm-profdata cannot merge the coverage of the tests",
				output_text(&captured),
			))
		}
	})
}

fn merged_binary<'run>(
	toolbox: &'run Toolbox<'run>,
	tool: &'run LlvmTool,
	choice: &'run Choice<'run>,
) -> LocalFuture<'run, Halted<(Key, PathBuf)>> {
	Box::pin(async move {
		let request = toolbox.request;
		let folder = profile_folder(request).join(binary_folder(&choice.binary.path));
		let merged = request
			.scratch
			.join(format!("{key}.profdata", key = choice.key));
		let unreadable = |error: io::Error| {
			broken(
				format!("cannot read the coverage of the tests: {error}"),
				"",
			)
		};
		let raw_list = raw_list(&folder).map_err(unreadable)?;
		if raw_list.is_empty() {
			fs::write(&merged, []).map_err(unreadable)?;
		} else {
			merge(toolbox, tool, &raw_list, &merged).await?;
		}
		Ok((choice.key, merged))
	})
}

fn raw_list(folder: &Path) -> io::Result<Vec<PathBuf>> {
	if !folder.exists() {
		return Ok(Vec::new());
	}
	let mut raw_list = Vec::new();
	for entry in fs::read_dir(folder)? {
		let path = entry?.path();
		if path
			.extension()
			.is_some_and(|extension| extension == RAW_EXTENSION)
		{
			raw_list.push(path);
		}
	}
	raw_list.sort();
	Ok(raw_list)
}

pub(crate) fn record_note(recorded: io::Result<()>) -> Option<String> {
	recorded
		.err()
		.map(|error| format!("cannot store a passed test binary, it will run again: {error}"))
}
