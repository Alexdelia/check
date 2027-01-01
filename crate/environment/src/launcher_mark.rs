use std::fs;
use std::path::Path;

const FILE_LIST: [(&str, &str); 8] = [
	("Pipfile", "pipenv"),
	("Pipfile.lock", "pipenv"),
	("hatch.toml", "hatch"),
	("noxfile.py", "nox"),
	("pdm.lock", "pdm"),
	("poetry.lock", "poetry"),
	("tox.ini", "tox"),
	("tox.toml", "tox"),
];
const PROJECT_FILE: &str = "pyproject.toml";
const TABLE_LIST: [(&str, &str); 4] = [
	("[tool.hatch.envs", "hatch"),
	("[tool.pdm", "pdm"),
	("[tool.poetry", "poetry"),
	("[tool.tox", "tox"),
];

pub(crate) fn locked_launcher_list(folder: &Path) -> impl Iterator<Item = &'static str> {
	FILE_LIST
		.iter()
		.filter(|(file, _)| folder.join(file).is_file())
		.map(|(_, name)| *name)
}

pub(crate) fn marked_launcher_list(folder: &Path) -> impl Iterator<Item = &'static str> {
	let text = fs::read(folder.join(PROJECT_FILE)).unwrap_or_default();
	let project = String::from_utf8_lossy(&text).into_owned();
	let table_list = TABLE_LIST
		.iter()
		.filter(move |(table, _)| {
			project
				.lines()
				.any(|line| line.trim_start().starts_with(table))
		})
		.map(|(_, name)| *name);
	locked_launcher_list(folder).chain(table_list)
}
