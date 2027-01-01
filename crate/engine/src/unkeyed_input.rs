use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use capture::{LocalFuture, on_thread};
use rust::{BuiltSource, BuiltTree, BuiltUnitSet, KeyedPlace, included_file_set};
use setting::Kind;
use tree::Tree;

use crate::check_job::CheckJob;
use crate::compiled_source::CompiledSource;
use crate::execution::Execution;

const DOCUMENTATION: &str = "rustdoc";
const MANIFEST: &str = "Cargo.toml";

pub(crate) struct Build {
	base_list: Vec<PathBuf>,
	includes: bool,
	input_set: BTreeSet<PathBuf>,
	outside_list: Vec<PathBuf>,
	root: PathBuf,
	target_dir: PathBuf,
	tree: Tree,
	unit_set: Option<BuiltUnitSet>,
}

impl Build {
	fn built_set(&self, root: &Path) -> io::Result<BTreeSet<PathBuf>> {
		let mut built_set = BuiltSource {
			base_list: &self.base_list,
			package_list: &self.package_list(),
			root,
			target_dir: &self.target_dir,
			unit_set: self.unit_set.as_ref(),
		}
		.read()?;
		if self.includes {
			built_set.extend(included_file_set(root, self.input_set.iter()));
		}
		Ok(built_set)
	}

	pub(crate) fn compiled_source(&self) -> io::Result<CompiledSource> {
		let root = fs::canonicalize(&self.root)?;
		let compiled_set: BTreeSet<PathBuf> = self
			.built_set(&root)?
			.iter()
			.filter_map(|path| path.strip_prefix(&root).ok())
			.map(Path::to_path_buf)
			.collect();
		let idle_set = BuiltTree {
			built_set: &compiled_set,
			input_set: &self.input_set,
			package_list: &self.package_list(),
			root: &root,
		}
		.idle_set();
		Ok(CompiledSource {
			compiled_set,
			idle_set,
		})
	}

	pub(crate) fn new(
		job: &CheckJob<'_>,
		execution: &Execution<'_>,
		target_dir: PathBuf,
		has_passed: bool,
	) -> Self {
		let check = &job.planned.check;
		Self {
			base_list: check.directory.ancestors().map(Path::to_path_buf).collect(),
			includes: check.preset.as_deref() == Some(DOCUMENTATION),
			input_set: job.ready.input_set.clone(),
			outside_list: match &check.kind {
				Kind::Command(command) => command.outside_list.clone(),
				Kind::Format(_) | Kind::Policy(_) | Kind::Test(_) => Vec::new(),
			},
			root: execution.admission.place.root.clone(),
			target_dir,
			tree: job.listing().get().tree.clone(),
			unit_set: execution
				.step
				.unit_set
				.borrow()
				.clone()
				.filter(|_| has_passed),
		}
	}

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
		let built_set = self.built_set(&root)?;
		Ok(KeyedPlace {
			input: &|path| self.input_set.contains(path),
			outside_list: &self.outside_list,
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
		let (Kind::Command(_), Some(target_dir)) =
			(&check.kind, execution.prepared.target_dir.clone())
		else {
			return Ok(Vec::new());
		};
		let build = Build::new(job, execution, target_dir, has_passed);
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
