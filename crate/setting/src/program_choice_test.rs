use crate::ProgramChoice;

#[test]
fn only_the_keys_that_choose_a_program_count() {
	let base = ProgramChoice::read(
		"extend = [\"base.toml\"]\npreset = [\"typos\"]\n[check.own]\ncommand = [\"a\"]\n",
	);
	assert_eq!(base.extend_list, ["base.toml"]);
	for same in [
		"preset = [\"typos\"]\nextend = [\"base.toml\"]\ntimeout = \"3m\"\n[check.own]\ninput = [\"x\"]\ncommand = [\"b\", \"c\"]\n",
		"# why\nextend = [\"base.toml\"]\npreset = [\"typos\"]\nexclude = [\"y\"]\n[shell]\nnix = true\n[check.own]\ncommand = [\"a\"]\n",
	] {
		assert_eq!(ProgramChoice::read(same), base, "{same}");
	}
	for other in [
		"preset = [\"typos\"]\n[check.own]\ncommand = [\"a\"]\n",
		"extend = [\"base.toml\"]\npreset = [\"typos\", \"shfmt\"]\n[check.own]\ncommand = [\"a\"]\n",
		"extend = [\"base.toml\"]\npreset = [\"typos\"]\n[check.own]\npreset = \"shfmt\"\n",
		"extend = [\"base.toml\"]\npreset = [\"typos\"]\n[check.own]\ncommand = [\"a\"]\nenable = false\n",
		"extend = [\"base.toml\"]\npreset = [\"typos\"]\n[check.own]\ncommand = [\"a\"]\n[check.shfmt]\n",
		"extend = [",
	] {
		assert_ne!(ProgramChoice::read(other), base, "{other}");
	}
}
