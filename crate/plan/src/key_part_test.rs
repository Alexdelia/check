use crate::test_support::bench::Bench;
use crate::test_support::outcome::ready;

const PROJECT: &str = "[check.a]\ncommand = [\"tool\", \"--config={root}/dx/a.toml\"]\ninput = [\"*.txt\", \"note\"]\nenv = { B = \"{root}/dx/b.toml\" }\n";
const FILE: &str = "[check.a]\ncommand = [\"tool\", \"--config\", \"dx/a.toml\"]\nfile = [\"*.txt\"]\ninput = [\"*.dic\"]\n";
const FILE_LIST: [(&str, &str); 6] = [
	("a.txt", "a"),
	("b/b.txt", "b"),
	("dx/a.toml", "a"),
	("dx/b.toml", "b"),
	("other.md", "o"),
	("word.dic", "w"),
];

type Change = fn(&mut Bench);

fn part(bench: &mut Bench, name: &str, text: &str) {
	drop(
		bench
			.environment
			.part_map
			.insert(name.to_owned(), text.to_owned()),
	);
}

fn settled(setting: &str) -> Bench {
	let mut bench = Bench::new(setting, &FILE_LIST);
	part(&mut bench, "program tool", "1");
	bench.pass();
	bench
}

fn assert_runs(setting: &str, change: Change, expected: &str) {
	let mut bench = settled(setting);
	assert!(
		!bench.outcome()[0].contains(" run "),
		"{setting}: not stored"
	);
	change(&mut bench);
	assert_eq!(bench.outcome(), [expected]);
}

fn assert_stored(setting: &str, change: Change) {
	let mut bench = settled(setting);
	let before = bench.outcome();
	change(&mut bench);
	assert_eq!(bench.outcome(), before);
}

#[test]
fn each_part_of_a_project_key_runs_it_again() {
	let case_list: [(Change, &str); 11] = [
		(
			|bench| part(bench, "program tool", "2"),
			"program tool changed",
		),
		(
			|bench| part(bench, "environment DX", "2"),
			"environment DX changed",
		),
		(|bench| part(bench, "path", "2"), "path changed"),
		(|bench| part(bench, "home .x", "2"), "home .x changed"),
		(
			|bench| bench.disk.write("a.txt", "2"),
			"input a.txt changed",
		),
		(|bench| bench.disk.write("c.txt", ""), "input c.txt changed"),
		(|bench| bench.disk.remove("a.txt"), "input a.txt changed"),
		(
			|bench| bench.disk.rename("a.txt", "c.txt"),
			"input a.txt changed +1",
		),
		(
			|bench| bench.disk.mode("a.txt", 0o755),
			"input a.txt changed",
		),
		(
			|bench| bench.disk.link("a.txt", "b/b.txt"),
			"input a.txt changed",
		),
		(|bench| bench.ignore("note", "n"), "input note changed"),
	];
	for (change, reason) in case_list {
		assert_runs(PROJECT, change, &format!("a run project: {reason}"));
	}
	assert_runs(
		PROJECT,
		|bench| bench.setting(&PROJECT.replace("\"tool\", ", "\"tool\", \"-v\", ")),
		"a run project: definition changed",
	);
	for name in ["dx/a.toml", "dx/b.toml"] {
		let mut bench = settled(PROJECT);
		let text = |known: &Bench| ready(&known.plan(), "a").promise.clone();
		part(&mut bench, "program tool", "1");
		bench.environment.unseen_text = Some("unseen".to_owned());
		let before = text(&bench);
		let outcome = bench.outcome();
		bench.disk.write(name, "2");
		assert_eq!(bench.outcome(), outcome, "{name}");
		assert_ne!(text(&bench), before, "{name}");
	}
}

#[test]
fn each_part_of_an_identity_runs_every_file_again() {
	let case_list: [(Change, &str); 5] = [
		(
			|bench| part(bench, "program tool", "2"),
			"program tool changed",
		),
		(
			|bench| bench.disk.write("dx/a.toml", "2"),
			"file dx/a.toml changed",
		),
		(
			|bench| bench.disk.write("word.dic", "2"),
			"input word.dic changed",
		),
		(
			|bench| bench.disk.write("b/new.dic", ""),
			"input b/new.dic changed",
		),
		(
			|bench| bench.setting(&FILE.replace("\"tool\", ", "\"tool\", \"-v\", ")),
			"definition changed",
		),
	];
	for (change, reason) in case_list {
		assert_runs(FILE, change, &format!("a run a.txt run b/b.txt: {reason}"));
	}
}

#[test]
fn what_belongs_to_1_file_runs_only_that_file() {
	let case_list: [(Change, &str); 5] = [
		(
			|bench| bench.disk.write("a.txt", "2"),
			"a passed 1 run a.txt: changed a.txt",
		),
		(
			|bench| bench.disk.mode("a.txt", 0o755),
			"a passed 1 run a.txt: changed a.txt",
		),
		(
			|bench| bench.disk.rename("a.txt", "c.txt"),
			"a passed 1 run c.txt: changed c.txt",
		),
		(|bench| bench.disk.remove("a.txt"), "a passed 1"),
		(|bench| bench.disk.link("a.txt", "b/b.txt"), "a passed 1"),
	];
	for (change, expected) in case_list {
		assert_runs(FILE, change, expected);
	}
}

#[test]
fn what_is_no_part_runs_nothing() {
	let case_list: [Change; 7] = [
		|bench| bench.disk.write("other.md", "2"),
		|bench| bench.disk.write("new.md", ""),
		|bench| bench.disk.remove("other.md"),
		|bench| bench.ignore("log.txt", "ignored"),
		|bench| {
			bench.disk.remove("a.txt");
			bench.disk.write("a.txt", "a");
		},
		|bench| bench.untrack("other.md"),
		|bench| {
			bench.shell_changed = true;
			bench.option.full = true;
		},
	];
	for setting in [FILE, PROJECT] {
		for change in case_list {
			assert_stored(setting, change);
		}
		for tail in [
			"hint = \"h\"\n",
			"slot = 3\n",
			"timeout = \"1m\"\n",
			"description = \"d\"\n",
			"stage = \"push\"\n",
		] {
			let bench = settled(setting);
			bench.setting(&format!("{setting}{tail}"));
			assert!(bench.outcome()[0].starts_with("a passed "), "{tail}");
		}
	}
}

#[test]
fn order_and_names_of_the_setting_run_nothing() {
	let bench = settled(
		"[check.a]\ncommand = [\"x\"]\n[check.b]\ncommand = [\"y\"]\ninput = [\"*.txt\"]\n",
	);
	bench.setting("[check.b]\ninput = [\"*.txt\"]\ncommand = [\"y\"]\n[check.a]\ninput = [\"*.txt\"]\ncommand = [\"x\"]\n");
	let outcome = bench.outcome();
	assert_eq!(outcome[0], "b passed 1");

	let renamed = settled(FILE);
	renamed.setting(&FILE.replace("check.a", "check.z"));
	assert_eq!(renamed.outcome(), ["z passed 2"]);
}

#[test]
fn glob_of_the_files_changes_no_key() {
	let bench = settled(FILE);
	bench.setting(&FILE.replace("file = [\"*.txt\"]", "file = [\"*.txt\", \"*.md\"]"));
	assert_eq!(
		bench.outcome(),
		["a passed 2 run other.md: changed other.md"]
	);
	bench.setting(&FILE.replace("file = [\"*.txt\"]", "file = [\"b/**\"]"));
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench.setting(&format!("exclude = [\"b\"]\n{FILE}"));
	assert_eq!(bench.outcome(), ["a passed 1"]);
}

#[test]
fn verdict_counts_in_every_worktree_at_any_depth() {
	for setting in [FILE, PROJECT] {
		let bench = settled(setting);
		let other = bench.beside("deep/er/place");
		other.setting(setting);
		for (name, text) in FILE_LIST {
			other.disk.write(name, text);
		}
		assert!(other.outcome()[0].starts_with("a passed "), "{setting}");
	}
}

#[test]
fn flight_is_the_work_left_to_do() {
	let bench = settled(FILE);
	bench.disk.write("a.txt", "2");
	let first = bench.plan();
	let flight = ready(&first, "a").flight();
	assert_eq!(ready(&bench.plan(), "a").flight(), flight);
	assert_eq!(ready(&first, "a").unit_count(), 2);
	bench.disk.write("b/b.txt", "2");
	assert_ne!(ready(&bench.plan(), "a").flight(), flight);
}

#[test]
fn version_of_what_judges_is_a_part() {
	let bench = Bench::new(
		"preset = [\"no-node\"]\n[check.a]\ncommand = [\"x\"]\n",
		&FILE_LIST,
	);
	let plan = bench.plan();
	let version = |name: &str| ready(&plan, name).record.part_map["version"].clone();
	assert_eq!(version("a"), env!("CARGO_PKG_VERSION"));
	assert!(version("no-node").starts_with("policy "));
}

#[test]
fn folders_that_read_the_same_files_have_their_own_key() {
	let bench = Bench::new(
		"[check.a]\ncommand = [\"x\"]\nmarker = \"p.json\"\ninput = [\"top.js\"]\n",
		&[("a/p.json", ""), ("b/p.json", ""), ("top.js", "")],
	);
	let plan = bench.plan();
	let run_list = &ready(&plan, "a").run_list;
	assert_ne!(run_list[0].key, run_list[1].key);
}

#[test]
fn text_rule_of_the_files_is_part_of_the_definition() {
	let bench = settled(FILE);
	let mut workspace = bench.workspace();
	workspace.project.check_list[0].file.text = true;
	let plan = bench.plan_of(&workspace).unwrap();
	assert_eq!(ready(&plan, "a").run_list.len(), 2);
}
