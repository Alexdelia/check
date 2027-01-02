use std::ffi::OsStr;
use std::fs;
use std::path::Path;

const TAG: &str = "CACHEDIR.TAG";

pub(crate) const REPORT_OF_COVERAGE: MarkedFolder = MarkedFolder {
	mark: ".gitignore",
	own_name_list: &["status.json"],
	text: "Created by coverage.py",
};

pub(crate) const TEST_CACHE: MarkedFolder = MarkedFolder {
	mark: TAG,
	own_name_list: &[".gitignore", TAG, "README.md", "d", "v"],
	text: "created by pytest",
};

pub(crate) const TYPE_CACHE: MarkedFolder = MarkedFolder {
	mark: TAG,
	own_name_list: &[".gitignore", TAG, "missing_stubs"],
	text: "created by mypy",
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct MarkedFolder {
	mark: &'static str,
	own_name_list: &'static [&'static str],
	text: &'static str,
}

impl MarkedFolder {
	pub(crate) fn holds(&self, path: &Path) -> bool {
		path.ancestors().any(|entry| {
			entry.file_name().is_some_and(|name| self.is_own(name))
				&& entry.parent().is_some_and(|folder| self.is_marked(folder))
		})
	}

	pub(crate) fn is_marked(&self, folder: &Path) -> bool {
		fs::read_to_string(folder.join(self.mark)).is_ok_and(|text| text.contains(self.text))
	}

	fn is_own(&self, name: &OsStr) -> bool {
		self.own_name_list.iter().any(|known| name == *known)
	}
}
