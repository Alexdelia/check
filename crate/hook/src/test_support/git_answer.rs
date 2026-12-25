use capture::test_support::ScriptedCapture;

pub(crate) const COMMON_DIRECTORY: [&str; 4] = [
	"git",
	"rev-parse",
	"--path-format=absolute",
	"--git-common-dir",
];
pub(crate) const HOOK_DIRECTORY: [&str; 5] = [
	"git",
	"rev-parse",
	"--path-format=absolute",
	"--git-path",
	"hooks",
];
pub(crate) const HOOKS_PATH_SETTING: [&str; 8] = [
	"git",
	"config",
	"--null",
	"--show-scope",
	"--show-origin",
	"--type=path",
	"--get-all",
	"core.hooksPath",
];
const WORKTREE_LIST: [&str; 4] = ["git", "worktree", "list", "--porcelain"];
const WORKTREE_ROOT: [&str; 4] = [
	"git",
	"rev-parse",
	"--path-format=absolute",
	"--show-toplevel",
];

const fn own_setting(scope: &'static str) -> [&'static str; 8] {
	[
		"git",
		"config",
		"--null",
		scope,
		"--no-includes",
		"--show-origin",
		"--get-all",
		"core.hooksPath",
	]
}

pub(crate) fn setting_answer(entry_list: &str, own_entry_list: &str) -> ScriptedCapture {
	setting_answer_beside(entry_list, own_entry_list, "")
}

pub(crate) fn setting_answer_beside(
	entry_list: &str,
	own_entry_list: &str,
	worktree_list: &str,
) -> ScriptedCapture {
	ScriptedCapture::default()
		.stdout(&HOOKS_PATH_SETTING, entry_list)
		.stdout(&own_setting("--local"), own_entry_list)
		.stdout(&own_setting("--worktree"), own_entry_list)
		.stdout(&COMMON_DIRECTORY, "/repo/.bare\n")
		.stdout(&WORKTREE_LIST, worktree_list)
		.stdout(&WORKTREE_ROOT, "/work\n")
}

pub(crate) fn unset_setting() -> ScriptedCapture {
	ScriptedCapture::default().code(&HOOKS_PATH_SETTING, 1_i32, "")
}
