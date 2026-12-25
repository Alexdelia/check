use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use capture::{LocalFuture, on_thread};
use rust::{BuiltSource, BuiltUnitSet, KeyedPlace, included_file_set};
use setting::{Kind, ToolCommand};
use tree::Tree;

use crate::check_job::CheckJob;
use crate::execution::Execution;

const DOCUMENTATION: &str = "rustdoc";
const MANIFEST: &str = "Cargo.toml";

struct Build {
	base_list: Vec<PathBuf>,
	command: ToolCommand,
	includes: bool,
	input_set: BTreeSet<PathBuf>,
	root: PathBuf,
	target_dir: PathBuf,
	tree: Tree,
	unit_set: Option<BuiltUnitSet>,
}

impl Build {
	fn package_list(&self) -> Vec<PathBuf> {
		self.input_set
			.iter()
			.filter(|path| path.file_name().is_some_and(|name| name == MANIFEST))
			.filter_map(|path| path.parent())
			.map(Path::to_path_buf)
			.collect()
	}

	fn unkeyed_input_list(&self) -> io::Result<Vec<PathBuf>> {
		let root = fs::canonicalize(&self.root)?;
		let mut built_set = BuiltSource {
			base_list: &self.base_list,
			package_list: &self.package_list(),
			root: &root,
			target_dir: &self.target_dir,
			unit_set: self.unit_set.as_ref(),
		}
		.read()?;
		if self.includes {
			built_set.extend(included_file_set(&root, self.input_set.iter()));
		}
		Ok(KeyedPlace {
			input: &|path| self.input_set.contains(path),
			outside_list: &self.command.outside_list,
			root: &root,
			tree: &self.tree,
		}
		.unkeyed_input_list(&built_set))
	}
}

pub(crate) fn unkeyed_input_list<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	has_passed: bool,
) -> LocalFuture<'call, io::Result<Vec<PathBuf>>> {
	Box::pin(async move {
		let check = &job.planned.check;
		let (Kind::Command(command), Some(target_dir)) =
			(&check.kind, execution.prepared.target_dir.clone())
		else {
			return Ok(Vec::new());
		};
		let build = Build {
			base_list: check.directory.ancestors().map(Path::to_path_buf).collect(),
			command: command.clone(),
			includes: check.preset.as_deref() == Some(DOCUMENTATION),
			input_set: job.ready.input_set.clone(),
			root: execution.admission.place.root.clone(),
			target_dir,
			tree: job.run.opened.workspace.listing.tree.clone(),
			unit_set: execution
				.step
				.unit_set
				.borrow()
				.clone()
				.filter(|_| has_passed),
		};
		on_thread(move || build.unkeyed_input_list()).await?
	})
}

pub(crate) fn unkeyed_message(path: &Path, tree: &Tree) -> String {
	let shown = path.display();
	let cause = if path.is_absolute() {
		format!("{shown} is outside of the repository and the build reads it")
	} else if tree.contains(path) {
		format!("{shown} is no input of the check and the build reads it")
	} else {
		format!("git ignores {shown}, which the build reads")
	};
	format!("{cause}: result not stored")
}
