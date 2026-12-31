use std::fmt::{self, Display, Formatter};
use std::path::{Path, PathBuf};

use hook::HookSetting;
use setting::FILE_NAME;
use workspace::{SettingFile, SettingOrigin, Target, Workspace, shown_word};

pub(crate) const HOOK_FOLDER: &str = "hooks";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HookDifference {
	pub read: PathBuf,
	pub used: PathBuf,
}

impl HookDifference {
	#[must_use]
	pub fn between(root: &Path, known: HookSetting, used: &SettingFile) -> Option<Self> {
		let is_there = |path: &Path| root.join(path).exists();
		let root_file = PathBuf::from(FILE_NAME);
		let named = match known {
			HookSetting::Default => root_file.clone(),
			HookSetting::Given(path) => path,
			HookSetting::NotInstalled => return None,
		};
		let read = if !is_there(&named) && is_there(&root_file) {
			root_file
		} else {
			named
		};
		let is_meant = used.origin == SettingOrigin::Typed && is_there(&read);
		(read != used.path && !is_meant).then(|| Self {
			read,
			used: used.path.clone(),
		})
	}

	pub(crate) fn of(workspace: &Workspace) -> Option<Self> {
		if matches!(workspace.target, Target::Commit(_) | Target::Message(_)) {
			return None;
		}
		let folder = workspace.git.as_ref()?.common_dir().join(HOOK_FOLDER);
		Self::between(
			&workspace.root,
			HookSetting::of(&folder),
			&workspace.setting,
		)
	}

	pub(crate) fn warning(&self) -> String {
		format!(
			"{self}: check hook install --config {word}",
			word = shown_word(&self.used)
		)
	}
}

impl Display for HookDifference {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		write!(
			f,
			"the git hooks read {read}, not {used}",
			read = self.read.display(),
			used = self.used.display()
		)
	}
}
