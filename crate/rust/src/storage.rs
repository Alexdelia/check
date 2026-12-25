use std::path::{Path, PathBuf};

use capture::LocalFuture;

use crate::TestMemory;
use crate::llvm_tool::LlvmTool;
use crate::profile_store::{ProfileMap, merged_profile_map, record_note};
use crate::selection::Choice;
use crate::test_end::Halted;
use crate::test_execution::TestExecution;
use crate::toolbox::Toolbox;

#[derive(Debug, Default)]
pub(crate) struct Stored {
	pub is_kept: bool,
	pub note_list: Vec<String>,
	pub profile_map: ProfileMap,
}

pub(crate) struct Storage<'run> {
	pub memory: &'run dyn TestMemory,
	pub moved_input: Option<&'run Path>,
	pub tool: Option<&'run LlvmTool>,
	pub toolbox: &'run Toolbox<'run>,
	pub unkeyed_input_list: &'run [PathBuf],
}

impl Storage<'_> {
	fn refusal(&self) -> Option<String> {
		if let Some(path) = self.moved_input {
			return Some(format!(
				"nothing is stored: {path} changed while the tests ran",
				path = path.display()
			));
		}
		let ignored = self.unkeyed_input_list.first()?;
		Some(format!(
			"nothing is stored: the build reads {path}, which is no input of the check",
			path = ignored.display()
		))
	}

	pub(crate) fn store<'run>(
		&'run self,
		execution: Option<&'run TestExecution>,
		selected_list: &'run [&'run Choice<'run>],
	) -> LocalFuture<'run, Halted<Stored>> {
		Box::pin(async move {
			let passed_list: Vec<&Choice<'_>> = selected_list
				.iter()
				.copied()
				.filter(|choice| execution.is_some_and(|done| done.has_passed(choice)))
				.collect();
			let profile_map = match self.tool {
				Some(tool) => merged_profile_map(self.toolbox, tool, &passed_list).await?,
				None => ProfileMap::new(),
			};
			let refusal = self.refusal();
			let is_kept = refusal.is_none();
			let note_list = if is_kept {
				passed_list
					.iter()
					.filter_map(|choice| {
						let profile = profile_map.get(&choice.key).map(PathBuf::as_path);
						record_note(self.memory.record(&choice.key, profile))
					})
					.collect()
			} else {
				refusal.into_iter().collect()
			};
			Ok(Stored {
				is_kept,
				note_list,
				profile_map,
			})
		})
	}
}
