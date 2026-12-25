use std::path::Path;

use source::{Code, Walk};
use toml::{Table, Value};

use crate::project_view::ProjectView;

const BUILD_SCRIPT: &str = "build.rs";
const DECLARATION: &str = "rerun-if-changed";
const PLACEHOLDER: &str = "{";
const PROC_MACRO: &str = "proc-macro";

pub(crate) fn hides_what_a_build_reads(
	project: &ProjectView<'_>,
	is_member: impl Fn(&Path) -> bool,
) -> bool {
	let Some(manifest_map) = project.listed_manifest_map() else {
		return true;
	};
	let member_list = || {
		manifest_map
			.iter()
			.filter(|(directory, _)| is_member(directory))
	};
	if member_list().any(|(_, manifest)| is_proc_macro(manifest)) {
		return true;
	}
	let named = member_list()
		.filter_map(|(directory, manifest)| Some(directory.join(build(manifest)?.as_str()?)));
	let found = project
		.path_list()
		.iter()
		.filter(|path| path.file_name().is_some_and(|name| name == BUILD_SCRIPT))
		.filter(|path| {
			path.parent().is_some_and(|directory| {
				is_member(directory) && manifest_map.get(directory).is_some_and(finds_script)
			})
		})
		.map(|path| path.to_path_buf());
	named
		.chain(found)
		.any(|script| !declares_what_it_reads(project, &script))
}

fn build(manifest: &Table) -> Option<&Value> {
	manifest.get("package")?.get("build")
}

fn declares_what_it_reads(project: &ProjectView<'_>, script: &Path) -> bool {
	let Ok(Some(text)) = project.read(script) else {
		return false;
	};
	let code = Code::of(&text);
	let access = code.file_access();
	let mut declaration_list = code
		.literal_list()
		.filter(|literal| literal.contains(DECLARATION))
		.peekable();
	declaration_list.peek().is_some()
		&& declaration_list.all(|literal| !literal.contains(PLACEHOLDER))
		&& access.walk == Walk::Absent
		&& !access.is_opaque
		&& !code.hides_inclusion()
}

fn finds_script(manifest: &Table) -> bool {
	manifest.contains_key("package")
		&& build(manifest).is_none_or(|value| *value == Value::Boolean(true))
}

fn is_proc_macro(manifest: &Table) -> bool {
	let library = manifest.get("lib");
	let is_set = |name: &str| {
		library
			.and_then(|table| table.get(name)?.as_bool())
			.unwrap_or(false)
	};
	let is_named = ["crate-type", "crate_type"]
		.iter()
		.filter_map(|name| library?.get(name)?.as_array())
		.flatten()
		.any(|kind| kind.as_str() == Some(PROC_MACRO));
	is_set(PROC_MACRO) || is_set("proc_macro") || is_named
}
