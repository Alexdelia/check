use crate::test_support::bench::Bench;

#[test]
fn glob_that_matches_nothing_is_told_with_its_line() {
	let setting = "[check.a]\ncommand = [\"x\"]\nfile = [\"*.txt\", \"b/*.scad\"]\ninput = [\"note\", \"gone\"]\n";
	let mut bench = Bench::new(setting, &[("a.txt", "a")]);
	bench.ignore("note", "n");
	assert_eq!(
		bench.plan().warning_list,
		[
			"check.toml:3: check.a: 'b/*.scad' matches no file",
			"check.toml:4: check.a: 'gone' matches no file"
		]
	);
}

#[test]
fn name_that_matches_nothing_beside_one_that_does_is_no_warning() {
	let setting = "[check.a]\ncommand = [\"x\"]\nfile = [\"*.sh\", \"*.zsh\", \".bashrc\", \"b/*.sh\"]\ninput = []\n";
	let bench = Bench::new(setting, &[("a.sh", "a")]);
	assert_eq!(
		bench.plan().warning_list,
		["check.toml:3: check.a: 'b/*.sh' matches no file"]
	);
	let other = Bench::new(setting, &[("b.txt", "a")]);
	assert_eq!(
		other.plan().warning_list,
		[
			"check.toml:3: check.a: '*.sh', '*.zsh' and 1 more match no file",
			"check.toml:3: check.a: 'b/*.sh' matches no file"
		]
	);
}

#[test]
fn regex_that_matches_nothing_or_takes_too_long_is_told_once() {
	let long = format!("{letter}!!", letter = "a".repeat(80));
	let slow = "{ regex = '^(?!b)(a|aa|a.)+$(?<!a)' }";
	let gone = "\u{e9}".repeat(70);
	let bench = Bench::new(
		&format!(
			"exclude = [{slow}]\n[check.a]\ncommand = [\"x\"]\ninput = []\nfile = [{{ regex = '^gone/{gone}' }}]\n\
			[check.b]\ncommand = [\"x\"]\ninput = []\nfile = [\"*\"]\n"
		),
		&[(&long, "1")],
	);
	let plan = bench.plan();
	assert_eq!(
		plan.warning_list,
		[
			format!(
				"check.toml:5: check.a: '^gone/{start}..' matches no file",
				start = "\u{e9}".repeat(54)
			),
			format!(
				"check.toml:1: regex takes too long on '{long}': such a file is judged and never repaired, write the regex simpler"
			)
		]
	);
	assert_eq!(
		bench.outcome()[1],
		format!("b run {long} run check.toml: new")
	);
}
