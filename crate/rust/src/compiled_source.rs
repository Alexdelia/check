use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::cargo_message::{Artifact, CargoLog, ScriptRun};
use crate::dependency_file::source_list;
use crate::workspace::{Package, Workspace};

pub(crate) const GIT_FOLDER: &str = ".git";
const INSTRUCTION_FILE_LIST: [&str; 2] = ["run/stdout", "output"];
const INSTRUCTION_LIST: [&str; 2] = ["cargo:rerun-if-changed=", "cargo::rerun-if-changed="];

pub(crate) fn compiled_source_set(
	log: &CargoLog,
	workspace: &Workspace,
	target_dir: &Path,
) -> BTreeSet<PathBuf> {
	let artifact_source = log.artifact_list.iter().filter_map(|artifact| {
		workspace
			.package(&artifact.package)
			.map(|package| artifact_source_list(artifact, package, workspace))
	});
	let script_source = log.script_list.iter().filter_map(|script| {
		workspace
			.package(&script.package)
			.map(|package| script_source_list(script, package))
	});
	artifact_source
		.chain(script_source)
		.flatten()
		.map(|path| normal(&path))
		.filter(|path| !path.starts_with(target_dir))
		.collect()
}

fn artifact_source_list(
	artifact: &Artifact,
	package: &Package,
	workspace: &Workspace,
) -> Vec<PathBuf> {
	artifact
		.file_list
		.iter()
		.flat_map(|file| source_list(file, &package.name))
		.map(|source| workspace.root.join(source))
		.chain([artifact.source.clone()])
		.collect()
}

pub(crate) fn instruction_text(folder: &Path) -> Option<String> {
	INSTRUCTION_FILE_LIST
		.iter()
		.find_map(|name| fs::read(folder.join(name)).ok())
		.map(|text| String::from_utf8_lossy(&text).into_owned())
}

pub(crate) fn instruction_list(folder: &Path) -> Vec<String> {
	instruction_text(folder)
		.unwrap_or_default()
		.lines()
		.filter_map(|line| {
			INSTRUCTION_LIST
				.iter()
				.find_map(|instruction| line.strip_prefix(instruction))
		})
		.map(|source| source.trim().to_owned())
		.collect()
}

pub(crate) fn normal(path: &Path) -> PathBuf {
	let mut normal = PathBuf::new();
	for component in path.components() {
		let is_parent = component == Component::ParentDir;
		if !(is_parent && normal.pop()) {
			normal.push(component);
		}
	}
	normal
}

fn script_source_list(script: &ScriptRun, package: &Package) -> Vec<PathBuf> {
	let Some(folder) = script.output_folder.parent() else {
		return Vec::new();
	};
	instruction_list(folder)
		.into_iter()
		.map(|source| package.directory.join(source))
		.filter(|source| source.is_file())
		.filter(|source| {
			source
				.components()
				.all(|part| part.as_os_str() != GIT_FOLDER)
		})
		.collect()
}
