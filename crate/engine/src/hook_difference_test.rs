use std::fs;
use std::path::{Path, PathBuf};

use hook::HookSetting;
use workspace::{SettingFile, SettingOrigin};

use crate::hook_difference::HookDifference;

fn told(root: &Path, known: HookSetting, origin: SettingOrigin, path: &str) -> Option<String> {
	let used = SettingFile {
		origin,
		path: PathBuf::from(path),
	};
	HookDifference::between(root, known, &used).map(|difference| difference.warning())
}

#[test]
fn file_the_hooks_do_not_read_is_told_unless_it_was_meant() {
	let folder = tempfile::tempdir().unwrap();
	let root = folder.path();
	fs::create_dir_all(root.join("d x")).unwrap();
	fs::write(root.join("d x/check.toml"), "").unwrap();
	let given = || HookSetting::Given(PathBuf::from("d x/check.toml"));
	let warning = Some(
		"the git hooks read check.toml, not d x/check.toml: check hook install --config 'd x/check.toml'"
			.to_owned(),
	);

	for (known, origin) in [
		(HookSetting::Default, SettingOrigin::Typed),
		(HookSetting::Default, SettingOrigin::Variable),
	] {
		assert_eq!(told(root, known, origin, "d x/check.toml"), warning);
	}
	for (known, path) in [
		(HookSetting::NotInstalled, "d x/check.toml"),
		(given(), "d x/check.toml"),
		(HookSetting::Default, "check.toml"),
	] {
		assert_eq!(told(root, known, SettingOrigin::Variable, path), None);
	}

	fs::write(root.join("check.toml"), "").unwrap();
	assert_eq!(
		told(
			root,
			HookSetting::Default,
			SettingOrigin::Typed,
			"d x/check.toml"
		),
		None
	);
	assert_eq!(
		told(root, given(), SettingOrigin::Root, "check.toml").as_deref(),
		Some(
			"the git hooks read d x/check.toml, not check.toml: check hook install --config check.toml"
		)
	);
	let gone = HookSetting::Given(PathBuf::from("gone.toml"));
	assert_eq!(told(root, gone, SettingOrigin::Root, "check.toml"), None);
}
