use crate::test_support::sample_load::{command_of, failure, only_check};

const JUDGE: &str = "[check.x]\ncommand = [\"x\"]\nfile = [\"*\"]\ninput = []\n";

fn limit(setting: &str) -> Option<usize> {
	command_of(only_check(setting)).file_limit
}

#[test]
fn own_command_gets_1_file_unless_it_takes_a_batch() {
	assert_eq!(limit(JUDGE), Some(1));
	assert_eq!(limit(&format!("{JUDGE}batch = false\n")), Some(1));
	assert_eq!(limit(&format!("{JUDGE}batch = true\n")), None);
	assert_eq!(limit("[check.x]\ncommand = [\"x\"]\n"), None);
	assert_eq!(limit("[check.shell-lint]\n"), None);
}

#[test]
fn batch_is_refused_where_it_says_nothing() {
	insta::assert_snapshot!(
		[
			"[check.x]\ncommand = [\"x\"]\nbatch = true\n",
			"[check.shell-lint]\nbatch = true\n",
			"[check.newline]\nbatch = true\n",
			"[check.x]\nformat = [\"x\"]\ninput = []\nbatch = true\n",
			"[check.x]\ncommand = [\"x\", \"-f={file}\"]\nfile = [\"*\"]\ninput = []\nbatch = true\n",
			"[check.x]\ncommand = [\"{file}\"]\nfile = [\"*\"]\ninput = []\nbatch = true\n",
			"[check.x]\ncommand = [\"x\"]\nfix = [\"x\", \"-f={file}\"]\nfile = [\"*\"]\ninput = []\nbatch = true\n",
			"[check.x]\ncommand = [\"x\"]\nfile = [\"*\"]\ninput = []\nbatch = 1\n",
		]
		.map(failure)
		.join("\n")
	);
}
