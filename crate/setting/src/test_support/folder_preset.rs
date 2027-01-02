use std::path::Path;
use std::sync::OnceLock;

use crate::load::load_with;
use crate::preset::{Catalog, parsed};
use crate::project_view::ProjectView;
use crate::{Check, FILE_NAME, Listing, Preset, Project, SettingError};

const CATALOG: Catalog = Catalog {
	find: |name| preset_list().iter().find(|preset| preset.name == name),
	name_list: || preset_list().iter().map(|preset| preset.name).collect(),
};

const TEXT_LIST: [(&str, &str); 4] = [
	(
		"ink",
		r#"
description = "format with patterns handed over"
format = ["ink", "--quiet", "-"]
file = ["*.py"]

[preset]
config = ["pyproject.toml#tool.ink"]
config_flag = "--config"
config_given = true
exclude_given = { key = ["exclude", "extend-exclude"], flag = "--force-exclude" }
start = "nearest"
"#,
	),
	(
		"flake",
		r#"
description = "lint that only knows the folder it starts in"
command = ["flake", "--"]
file = ["*.py"]
batch = true
parser = "gcc"

[preset]
config = [".flake", "setup.cfg#flake", "tox.ini#flake"]
start = "outermost"
"#,
	),
	(
		"solve",
		r#"
description = "types of a whole folder"
command = ["solve", "--strict"]
exclude = ["sample/"]
file = ["*.py"]
argument = ["--own"]
parser = "gcc"
stage = "push"
target = ["."]

[preset]
config = ["solve.ini", "pyproject.toml#tool.solve", "setup.cfg#solve"]
target_key = ["files", "packages"]
unit = "folder"
"#,
	),
	(
		"lock",
		r#"
description = "every locked folder"
command = ["lock", "--check"]
fix = ["lock"]
stage = "push"
target = ["{file}"]

[preset]
config = ["lock.toml", "pyproject.toml#tool.lock"]
start = "nearest"
unit = "folder"
"#,
	),
];

pub(crate) fn folder_check(
	setting: &str,
	file_list: &[(&str, &str)],
) -> Result<Check, SettingError> {
	folder_project(setting, file_list).map(|mut project| project.check_list.remove(0))
}

pub(crate) fn folder_project(
	setting: &str,
	file_list: &[(&str, &str)],
) -> Result<Project, SettingError> {
	let content = |path: &Path| {
		file_list
			.iter()
			.find(|&&(name, _)| Path::new(name) == path)
			.map(|&(_, text)| text.to_owned())
			.or_else(|| (path == Path::new(FILE_NAME)).then(|| setting.to_owned()))
	};
	let path_list: Vec<&Path> = file_list.iter().map(|&(name, _)| Path::new(name)).collect();
	let listing = Listing {
		path_list: &path_list,
		read_list: &|wanted| {
			wanted
				.iter()
				.map(|path| content(path).map(String::into_bytes))
				.collect()
		},
	};
	load_with(
		Path::new(FILE_NAME),
		ProjectView::new(&|path| Ok(content(path)), Some(listing)),
		CATALOG,
	)
}

fn preset_list() -> &'static [Preset] {
	static LIST: OnceLock<Vec<Preset>> = OnceLock::new();
	LIST.get_or_init(|| {
		TEXT_LIST
			.iter()
			.map(|&(name, text)| parsed(name, text).unwrap())
			.collect()
	})
}
