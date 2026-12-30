use std::path::Path;

use super::repository_view::RepositoryView;

const FILE_LIST: [&str; 5] = [
	".codespellrc",
	".pep8",
	"pyproject.toml",
	"setup.cfg",
	"tox.ini",
];
const OFF_LIST: [&str; 4] = ["0", "false", "no", "off"];
const TABLE_START: &str = "tool.";

#[derive(Clone, Copy, Debug)]
pub(super) struct WriterSetting {
	pub key: &'static str,
	pub section_list: &'static [&'static str],
}

impl WriterSetting {
	pub(super) fn file(&self, argv: &[String], view: &RepositoryView) -> Option<String> {
		argv.iter()
			.map(String::as_str)
			.chain(FILE_LIST)
			.map(|name| name.rsplit('=').next().unwrap_or(name))
			.find(|name| {
				let path = Path::new(name.strip_prefix("./").unwrap_or(name));
				view.holds(path) && view.text(path).is_some_and(|text| self.is_set(&text))
			})
			.map(str::to_owned)
	}

	fn is_on(&self, line: &str) -> bool {
		let (key, value) = line.split_once(['=', ':']).unwrap_or((line, ""));
		key.trim().replace('_', "-") == self.key
			&& !OFF_LIST.contains(&value.trim().to_lowercase().as_str())
	}

	fn is_set(&self, text: &str) -> bool {
		let mut is_own = false;
		text.lines().map(str::trim).any(|line| {
			if let Some(section) = line
				.strip_prefix('[')
				.and_then(|rest| rest.split(']').next())
			{
				let name = section.trim();
				is_own = self
					.section_list
					.contains(&name.strip_prefix(TABLE_START).unwrap_or(name));
				return false;
			}
			is_own && self.is_on(line)
		})
	}
}
