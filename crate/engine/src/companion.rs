use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use plan::ReadyCheck;
use rewrite::Companion;
use setting::ToolFormat;
use verdict::Subject;

pub(crate) fn companion_list(
	format: &ToolFormat,
	ready: &ReadyCheck,
	root: &Path,
	subject_list: &[Subject],
) -> Vec<Companion> {
	let subject_set: BTreeSet<&Path> = subject_list.iter().filter_map(Subject::path).collect();
	let run_set: BTreeSet<&Path> = ready
		.run_list
		.iter()
		.filter_map(|unit| unit.subject.path())
		.collect();
	let folder_set: BTreeSet<&Path> = subject_set
		.iter()
		.flat_map(|path| path.ancestors().skip(1))
		.collect();
	let found_set: BTreeSet<PathBuf> = folder_set
		.iter()
		.flat_map(|folder| {
			format
				.config_name_list
				.iter()
				.map(move |name| folder.join(name))
		})
		.chain(format.config_path_list.iter().map(PathBuf::from))
		.chain(ready.ignored_list.iter().cloned())
		.chain(ready.input_set.iter().cloned())
		.filter(|path| !subject_set.contains(path.as_path()) && !run_set.contains(path.as_path()))
		.collect();
	found_set
		.into_iter()
		.map(|path| Companion::found(root, path))
		.collect()
}
