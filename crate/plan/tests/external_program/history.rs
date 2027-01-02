use crate::sandbox::Sandbox;

const ARGUMENT: &str =
	"[check.a]\ncommand = [\"tool\", \"-c\", \"! git log | tool\"]\nmarker = \"check.toml\"\n";
const NO_WORD: &str = "[check.a]\ncommand = [\"tool\", \"digit legit_git .gitignore\"]\n[check.b]\ncommand = [\"tool\", \"note.txt\"]\n";
const PASSED: [&str; 1] = ["a passed 1 run []"];
const RUN: [&str; 1] = ["a passed 0 run []"];

fn passed(setting: &str) -> Sandbox {
	let mut sandbox = Sandbox::new(
		setting,
		&[
			("dx/a.sh", "git describe --tags\n"),
			("note.txt", "digits\n"),
		],
	);
	sandbox.option.full = true;
	sandbox.pass();
	sandbox
}

#[test]
fn command_that_names_git_reads_the_history() {
	for setting in [
		ARGUMENT,
		"[check.a]\ncommand = [\"tool\", \"dx/a.sh\"]\nmarker = \"check.toml\"\n",
		"[check.a]\ncommand = [\"tool\", \"--script={root}/dx/a.sh\"]\nmarker = \"check.toml\"\ninput = [\"check.toml\"]\n",
	] {
		let sandbox = passed(setting);
		assert_eq!(sandbox.outcome(), PASSED, "{setting}");
		for change in [
			&["commit", "--quiet", "--allow-empty", "--message", "two"][..],
			&["tag", "v1"],
			&["switch", "--quiet", "--create", "other"],
			&["switch", "--quiet", "--detach"],
		] {
			sandbox.git(change);
			assert_eq!(sandbox.outcome(), RUN, "{setting} {change:?}");
			sandbox.pass();
			assert_eq!(sandbox.outcome(), PASSED, "{setting} {change:?}");
		}
	}
}

#[test]
fn command_without_the_word_does_not() {
	let sandbox = passed(NO_WORD);
	let before = sandbox.outcome();
	sandbox.git(&["commit", "--quiet", "--allow-empty", "--message", "two"]);
	assert_eq!(sandbox.outcome(), before);
}
