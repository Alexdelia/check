use std::collections::BTreeSet;
use std::path::PathBuf;

use capture::LocalFuture;
use once::Key;

use crate::TestMemory;
use crate::disk_input::DiskInput;
use crate::llvm_tool::LlvmTool;
use crate::profile_store::{ProfileMap, merged_profile_map, record_note};
use crate::selection::Choice;
use crate::test_end::Halted;
use crate::test_execution::TestExecution;
use crate::toolbox::Toolbox;

#[derive(Clone, Debug, Default)]
pub(crate) struct Stored {
	pub is_kept: bool,
	pub key_set: BTreeSet<Key>,
	pub note_list: Vec<String>,
	pub profile_map: ProfileMap,
}

pub(crate) struct Storage<'run> {
	pub disk: &'run DiskInput,
	pub input_list: &'run [PathBuf],
	pub memory: &'run dyn TestMemory,
	pub tool: Option<&'run LlvmTool>,
	pub toolbox: &'run Toolbox<'run>,
	pub unkeyed_input_list: &'run [PathBuf],
}

impl Storage<'_> {
	fn input_refusal(&self) -> Option<String> {
		let root = self.toolbox.request.root;
		if let Some(path) = self.disk.moved(root, self.input_list) {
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

	fn refusal(&self) -> LocalFuture<'_, Option<String>> {
		Box::pin(async move {
			if let Some(text) = self.input_refusal() {
				return Some(text);
			}
			self.memory.obstacle().await
		})
	}

	pub(crate) fn store<'run>(
		&'run self,
		execution: Option<&'run TestExecution>,
		selected_list: &'run [&'run Choice<'run>],
		known: Stored,
	) -> LocalFuture<'run, Halted<Stored>> {
		Box::pin(async move {
			let passed_list: Vec<&Choice<'_>> = selected_list
				.iter()
				.copied()
				.filter(|choice| execution.is_some_and(|done| done.has_passed(choice)))
				.collect();
			self.stored(&passed_list, &known).await
		})
	}

	pub(crate) fn stored<'run>(
		&'run self,
		passed_list: &'run [&'run Choice<'run>],
		known: &'run Stored,
	) -> LocalFuture<'run, Halted<Stored>> {
		Box::pin(async move {
			let open_list: Vec<&Choice<'_>> = passed_list
				.iter()
				.copied()
				.filter(|choice| !known.key_set.contains(&choice.key))
				.collect();
			let mut stored = known.clone();
			if let Some(tool) = self.tool {
				let profile_map = merged_profile_map(self.toolbox, tool, &open_list).await?;
				stored.profile_map.extend(profile_map);
			}
			let refusal = self.refusal().await;
			stored.is_kept = refusal.is_none();
			if let Some(text) = refusal {
				stored.note_list = vec![text];
				return Ok(stored);
			}
			for choice in open_list {
				let profile = stored.profile_map.get(&choice.key).map(PathBuf::as_path);
				let recorded = self.memory.record(&choice.key, profile);
				stored.note_list.extend(record_note(recorded));
				let _: bool = stored.key_set.insert(choice.key);
			}
			Ok(stored)
		})
	}
}
