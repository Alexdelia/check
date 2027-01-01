use std::path::Path;

use crate::test_support::sample_load::{failure, load_repository, only_check, project};
use crate::{Check, FILE_NAME, FileRule};

const LINT: &str = "[check.shell-lint]\n";
const OWN: &str = "[check.x]\ncommand = [\"x\"]\ninput = []\n";

fn chosen(rule: &FileRule, path_list: &[&'static str]) -> Vec<&'static str> {
	path_list
		.iter()
		.copied()
		.filter(|path| rule.selects(Path::new(path)))
		.collect()
}

fn scripts(rule: &FileRule, path_list: &[&'static str]) -> Vec<&'static str> {
	path_list
		.iter()
		.copied()
		.filter(|path| rule.needs_shebang(Path::new(path), true))
		.collect()
}

fn with_line(table: &str, line: &str) -> Check {
	only_check(&format!("{table}{line}\n"))
}

#[test]
fn regex_narrows_the_files_of_a_preset() {
	let file = with_line(LINT, "file = [{ regex = '^src/' }]").file;
	assert_eq!(
		chosen(
			&file,
			&["src/a.sh", "src/a.py", "a.sh", "src/a.generated.sh"]
		),
		["src/a.sh"]
	);
	assert_eq!(scripts(&file, &["src/run", "run"]), ["src/run"]);
}

#[test]
fn regex_of_a_command_starts_with_every_file() {
	let file = with_line(OWN, "file = [{ regex = 'a' }, { regex = 'b$' }]").file;
	assert_eq!(chosen(&file, &["ab", "a", "b", "x/a/b"]), ["ab", "x/a/b"]);
	let mixed = with_line(OWN, "file = [\"*.md\", \"*.txt\", { regex = '^a' }]").file;
	assert_eq!(
		chosen(&mixed, &["a.md", "a.txt", "b.md", "a.rs"]),
		["a.md", "a.txt"]
	);
}

#[test]
fn names_replace_those_of_a_preset_and_keep_its_scripts_below_their_folders() {
	for (line, wanted) in [
		("file = [\"*.zsh\"]", vec!["run", "src/run", "dx/in/run"]),
		("file = [\"src/*.zsh\"]", vec!["src/run"]),
		(
			"file = [\"{src,dx}/**/*.zsh\"]",
			vec!["src/run", "dx/in/run"],
		),
		("file = [\"/dx/in/a.zsh\"]", vec![]),
		(
			"file = [\"*.zsh\", \"!src/\", { regex = '/' }]",
			vec!["dx/in/run"],
		),
	] {
		let file = with_line(LINT, line).file;
		assert_eq!(
			scripts(&file, &["run", "src/run", "dx/in/run"]),
			wanted,
			"{line}"
		);
		assert!(!file.selects(Path::new("a.sh")), "{line}");
	}
}

#[test]
fn negated_name_beside_a_regex_takes_away_from_the_usual_names() {
	let line = "file = [{ regex = '^src/' }, \"!src/gen/\"]";
	let path_list = ["src/a.sh", "src/a.py", "src/gen/a.sh", "a.sh"];
	let of_preset = with_line(LINT, line).file;
	assert_eq!(chosen(&of_preset, &path_list), ["src/a.sh"]);
	assert_eq!(
		scripts(&of_preset, &["src/run", "src/gen/run", "run"]),
		["src/run"]
	);
	assert_eq!(
		chosen(&with_line(OWN, line).file, &path_list),
		["src/a.sh", "src/a.py"]
	);
}

#[test]
fn each_entry_of_exclude_takes_away_alone() {
	let line =
		"file = [\"**\"]\nexclude = [\"a/\", { regex = '^b' }, { regex = 'c$' }, \"!b/keep\"]";
	let file = with_line(OWN, line).file;
	assert_eq!(
		chosen(&file, &["a/x", "b/x", "x/c", "b/keep", "x"]),
		["b/keep", "x"]
	);
	let whole = project(&format!(
		"exclude = [{{ regex = '^b' }}, \"!b/keep\"]\n{OWN}file = [\"**\"]\n"
	));
	assert_eq!(
		chosen(&whole.check_list[0].file, &["b/x", "b/keep", "x"]),
		["b/keep", "x"]
	);
	assert!(whole.exclude.excludes(Path::new("b/x")));
}

#[test]
fn regex_is_a_part_of_the_definition() {
	let text_list = [
		"file = [\"**\"]",
		"file = [{ regex = 'a' }]",
		"file = [{ regex = 'b' }]",
		"file = [\"**\"]\nexclude = [{ regex = 'a' }]",
		"file = [\"**\"]\nexclude = [\"a\"]",
	];
	let mut definition_list = text_list.map(|line| with_line(OWN, line).definition());
	definition_list.sort();
	assert!(
		definition_list
			.windows(2)
			.all(|pair| matches!(pair, [one, other] if one != other))
	);
	let of_top =
		|line: &str| project(&format!("{line}\n{OWN}file = [\"**\"]\n")).check_list[0].definition();
	assert_ne!(
		of_top("exclude = [{ regex = 'a' }]"),
		of_top("exclude = [{ regex = 'b' }]")
	);
}

#[test]
fn wrong_regex_is_told_with_its_place() {
	insta::assert_snapshot!(
		[
			"exclude = [{ regex = '^(a' }]\n",
			"[check.x]\ncommand = [\"x\"]\ninput = []\nfile = [\n\t\"a\",\n\t{ regex = 'a(?i)' },\n]\n",
			"[check.x]\nfile = [{ glob = 'a' }]\n",
			"[check.x]\nfile = [{ regex = 'a', glob = 'a' }]\n",
			"[check.x]\nfile = [{ regex = 1 }]\n",
			"[check.x]\nfile = [1]\n",
			"[check.x]\nfile = []\n",
			"[check.x]\ncommand = [\"x\"]\ninput = [{ regex = 'a' }]\n",
			"[check.x]\nexclude = [\"!a\"]\n",
		]
		.map(failure)
		.join("\n")
	);
}

#[test]
fn exclude_of_a_command_without_files_is_told() {
	let told = |text: &str| project(text).warning_list;
	assert_eq!(
		told("[check.x]\ncommand = [\"x\"]\nexclude = [\"raw\", \"!raw/a\"]\n"),
		[
			"check.toml:3: check.x: 'exclude' does nothing here, the command is given no files: input = [\"**\", \"!<pattern>\"] says which do not count, with patterns that do not match 'raw/a', 'input' gives nothing back"
		]
	);
	assert_eq!(
		told(
			"[check.x]\ncommand = [\"x\"]\nmarker = \"a\"\ninput = [\"b/\"]\nexclude = [\"raw\"]\n"
		),
		[""; 0]
	);
	assert_eq!(
		told(&format!("{OWN}file = [\"a\"]\nexclude = [\"b\"]\n")),
		[""; 0]
	);
}

#[test]
fn file_is_judged_when_its_regex_gives_up() {
	let long = format!("{letter}!!", letter = "a".repeat(40));
	let slow = "{ regex = '^(?!b)(a|aa|a.)+$(?<!a)' }";
	let narrowed = with_line(OWN, &format!("file = [{slow}]")).file;
	assert!(narrowed.selects(Path::new(&long)));
	assert!(!narrowed.selects(Path::new("b")));
	let taken = with_line(OWN, &format!("file = [\"**\"]\nexclude = [{slow}]")).file;
	assert!(taken.selects(Path::new(&long)));
	assert!(!taken.selects(Path::new("ab")));
	let script = with_line(LINT, &format!("file = [{slow}]")).file;
	assert!(script.needs_shebang(Path::new(&long), true));
}

#[test]
fn slot_of_a_preset_that_compiles_is_told() {
	let of = |name: &str| {
		load_repository(&[(FILE_NAME, &format!("[check.{name}]\nslot = 2\n"))]).unwrap()
	};
	let mut clippy = of("clippy");
	assert_eq!(
		clippy.warning_list,
		[
			"check.toml:2: check.clippy: 'slot' does nothing here, it takes the processors that are free: take it out"
		]
	);
	let check = clippy.check_list.remove(0);
	assert_eq!((check.slot, check.is_slot_fixed), (Some(4), false));
	let mut typos = of("typos");
	assert_eq!(typos.warning_list, [""; 0]);
	assert!(typos.check_list.remove(0).is_slot_fixed);
}
