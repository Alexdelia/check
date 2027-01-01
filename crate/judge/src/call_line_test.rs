use std::path::{Path, PathBuf};

use setting::{CommandGroup, ToolCommand};

use crate::call_line::CallLine;

fn command(argv: &str, group: &str, variant_list: &[&str]) -> ToolCommand {
	ToolCommand {
		argv: word_list(argv),
		argv_group_list: vec![CommandGroup {
			argv: word_list(group),
			directory: PathBuf::from("one"),
			fix: None,
		}],
		variant_list: variant_list.iter().map(|text| word_list(text)).collect(),
		..ToolCommand::default()
	}
}

fn shown(command: &ToolCommand, folder: &str) -> Vec<String> {
	CallLine::list_of(command)
		.iter()
		.map(|line| line.argv_in(Path::new(folder)).join(" "))
		.collect()
}

fn word_list(text: &str) -> Vec<String> {
	text.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn variant_fills_its_place_in_every_folder() {
	let filled = command(
		"tool {variant} --",
		"tool --own {variant} --",
		&["", "--features a"],
	);
	assert_eq!(shown(&filled, ""), ["tool --", "tool --features a --"]);
	assert_eq!(
		shown(&filled, "one"),
		["tool --own --", "tool --own --features a --"]
	);
	assert_eq!(
		shown(&filled, "one/deep"),
		["tool --", "tool --features a --"]
	);
}

#[test]
fn line_without_a_variant_runs_once() {
	assert_eq!(shown(&command("tool {variant}", "own", &[]), ""), ["tool"]);
	assert_eq!(shown(&command("tool", "own", &["a", "b"]), "one"), ["own"]);
}
