use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use serde_json::Value;

use crate::test_support::sample_load::{load_repository, shown};
use crate::test_support::schema_judge::accepts;
use crate::{FILE_NAME, KEY_LIST, Key, KeyPlace, Subject, schema};

const TRACKED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../doc/check.schema.json");
const DECIDED_LIST: [&str; 13] = [
	"argument",
	"batch",
	"config",
	"env",
	"exclude",
	"file",
	"finding_exit",
	"fix",
	"marker",
	"network",
	"parser",
	"program",
	"target",
];
const KIND_LIST: [&str; 8] = [
	"actionlint",
	"commit-message",
	"file-size",
	"nix-build",
	"nixfmt",
	"ruff",
	"test",
	"typos",
];

fn base(subject: Subject, name: &str) -> &'static str {
	match subject {
		Subject::Command => "[check.x]\ncommand = [\"x\"]\n",
		Subject::Format => "[check.x]\nformat = [\"x\"]\n",
		Subject::Message => "[check.commit-message]\n",
		Subject::Policy => "[check.syntax]\n",
		Subject::PresetCommand if name == "marker" => "[check.clippy]\n",
		Subject::PresetCommand | Subject::PresetFolder => "[check.typos]\n",
		Subject::PresetFormat => "[check.ruff-format]\n",
		Subject::Test => "[check.test]\n",
	}
}

fn beside(subject: Subject, name: &str) -> &'static str {
	match (subject, name) {
		(Subject::Command, "batch") => "file = [\"*\"]\ninput = []\n",
		(Subject::Command, "file") | (Subject::Format, _) if name != "input" => "input = []\n",
		(Subject::Command, "warning_fails") => "parser = \"gcc\"\n",
		_ => "",
	}
}

fn judged(text: &str) -> bool {
	static SCHEMA: LazyLock<Value> = LazyLock::new(schema);
	let value = toml::Value::Table(text.parse().unwrap());
	accepts(&SCHEMA, &serde_json::to_value(value).unwrap())
}

fn read(text: &str) -> Result<(), String> {
	let other = if text.contains("after =") {
		"\n[check.a]\ncommand = [\"a\"]\n[check.b]\ncommand = [\"b\"]\n"
	} else {
		""
	};
	load_repository(&[(FILE_NAME, &format!("{text}{other}")), ("dx/lint.toml", "")])
		.map(drop)
		.map_err(|error| shown(&error))
}

fn text_list(key: &Key, value: &str) -> Vec<String> {
	let line = format!("{name} = {value}\n", name = key.name);
	match key.place {
		KeyPlace::Check(subject_list) => subject_list
			.iter()
			.filter(|&&subject| {
				!(subject == Subject::PresetFolder
					|| (subject == Subject::Test && matches!(key.name, "exclude" | "file"))
					|| matches!(key.name, "command" | "format" | "preset")
					|| (subject == Subject::Message && key.name == "stage"))
			})
			.map(|&subject| {
				format!(
					"{base}{beside}{line}",
					base = base(subject, key.name),
					beside = beside(subject, key.name)
				)
			})
			.collect(),
		KeyPlace::Hook => vec![format!("[hook]\n{line}")],
		KeyPlace::Option(preset_list) => preset_list
			.iter()
			.map(|preset| {
				let needed = match (*preset, key.name) {
					("pattern", "pattern") => "",
					("pattern", _) => "pattern = \"a\"\n",
					("commit-message", "scope" | "type") => "convention = \"conventional\"\n",
					_ => "",
				};
				format!("[check.{preset}]\n{needed}{line}")
			})
			.collect(),
		KeyPlace::ExcludeGiven | KeyPlace::Package | KeyPlace::Preset | KeyPlace::Replacement => {
			Vec::new()
		}
		KeyPlace::Root => vec![line],
		KeyPlace::Shell if matches!(key.name, "command" | "nix") => {
			vec![format!("[shell]\n{line}")]
		}
		KeyPlace::Shell if key.name == "pass_env" => {
			vec![format!("[shell]\ncommand = [\"a\"]\n{line}")]
		}
		KeyPlace::Shell => vec![format!("[shell]\nnix = true\n{line}")],
	}
}

#[test]
fn reader_and_schema_take_the_good_sample_of_every_key() {
	let is_read = |key: &&Key| key.place != KeyPlace::Shell || key.name != "config";
	let refused_list: Vec<String> = KEY_LIST
		.iter()
		.filter(is_read)
		.flat_map(|key| text_list(key, &key.value.good()))
		.filter_map(|text| {
			let cause = read(&text).err();
			let is_judged = judged(&text);
			(cause.is_some() || !is_judged).then(|| format!("{text}{cause:?} schema {is_judged}"))
		})
		.collect();
	assert!(
		refused_list.is_empty(),
		"{list}",
		list = refused_list.join("\n\n")
	);
}

#[test]
fn reader_and_schema_refuse_the_bad_sample_of_every_key() {
	let taken_list: Vec<String> = KEY_LIST
		.iter()
		.flat_map(|key| text_list(key, key.value.bad()))
		.filter(|text| read(text).is_ok() || judged(text))
		.collect();
	assert!(
		taken_list.is_empty(),
		"{list}",
		list = taken_list.join("\n\n")
	);
}

#[test]
fn reader_and_schema_refuse_a_key_in_a_wrong_place() {
	for text in [
		"chek = 1\n",
		"command = [\"a\"]\n",
		"[hook]\nfixx = true\n",
		"[shell]\nfix = true\n",
		"[check.typos]\nlimit = 3\n",
		"[check.file-size]\nlimt = 3\n",
		"[check.x]\ncommand = [\"x\"]\nargument = [\"a\"]\n",
		"[check.x]\nformat = [\"x\"]\ninput = []\nfix = [\"a\"]\n",
		"[check.x]\ncommand = [\"x\"]\nformat = [\"x\"]\n",
		"[check.x]\ncommand = [\"x\"]\nlimit = 3\n",
		"[check.run]\ncommand = [\"x\"]\n",
		"[check.Name]\ncommand = [\"x\"]\n",
	] {
		assert!(read(text).is_err(), "{text}");
		assert!(!judged(text), "{text}");
	}
}

#[test]
fn preset_under_another_name_takes_the_options_of_its_preset() {
	let text = "[check.short]\npreset = \"file-size\"\nlimit = 3\n";
	assert_eq!(read(text), Ok(()));
	assert!(judged(text));
}

#[test]
fn tracked_schema_is_the_one_of_the_code() {
	let text = fs::read_to_string(Path::new(TRACKED)).unwrap();
	let tracked: Value = serde_json::from_str(&text).unwrap();
	assert!(
		tracked == schema(),
		"write it again: check schema > doc/check.schema.json"
	);
}

#[test]
fn reader_and_schema_take_the_same_keys_on_every_kind_of_preset() {
	let mut differing_list = Vec::new();
	for preset in KIND_LIST {
		let needed = if preset == "nix-build" {
			"attribute = [\"default\"]\n"
		} else {
			""
		};
		for key in KEY_LIST
			.iter()
			.filter(|key| key.is_of_check() && DECIDED_LIST.contains(&key.name))
		{
			let text = format!(
				"[check.{preset}]\n{needed}{name} = {value}\n",
				name = key.name,
				value = key.value.good()
			);
			let cause = read(&text).err();
			if cause.is_none() != judged(&text) {
				differing_list.push(format!("{text}{cause:?}"));
			}
		}
	}
	assert!(
		differing_list.is_empty(),
		"{list}",
		list = differing_list.join("\n\n")
	);
}

#[test]
fn reader_and_schema_take_exclude_on_a_project_preset_only_beside_a_marker() {
	let exclude = "exclude = [\"a/\"]\n";
	let marker = "marker = \"Cargo.toml\"\n";
	for (preset, line_list, is_right) in [
		("clippy", [exclude, ""], false),
		("clippy", [marker, ""], true),
		("clippy", [exclude, marker], true),
		("nix-flake", [exclude, marker], true),
		("test", [exclude, marker], false),
		("test", [marker, ""], false),
		("typos", [exclude, marker], false),
	] {
		let text = format!("[check.{preset}]\n{line}", line = line_list.concat());
		assert_eq!(read(&text).is_ok(), is_right, "{text}");
		assert_eq!(judged(&text), is_right, "{text}");
	}
}

#[test]
fn own_command_under_the_name_of_a_preset_takes_its_keys() {
	for text in [
		"[check.file-size]\ncommand = [\"x\"]\nfix = [\"y\"]\n",
		"[check.file-size]\npreset = \"typos\"\nfix = [\"y\"]\n",
		"[check.typos]\nformat = [\"x\"]\ninput = []\n",
	] {
		assert_eq!(read(text), Ok(()), "{text}");
		assert!(judged(text), "{text}");
	}
}
