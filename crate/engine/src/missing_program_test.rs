use workspace::ShellState;

use crate::missing_program::program_help;

#[test]
fn help_says_where_each_program_comes_from() {
	assert_eq!(
		program_help(&ShellState::None, "ruff, own-tool"),
		"install ruff: uv tool install ruff; install own-tool"
	);
}
