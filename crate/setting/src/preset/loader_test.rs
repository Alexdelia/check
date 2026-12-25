use std::path::Path;

use crate::preset::test_support::Request;
use crate::{Project, SettingError, initial_file, load, preset_list};

const SETTING: &str = "check.toml";
const WANTED: &str = "advisory ascii-only clippy deadnix deny file-size nixfmt no-comment no-lint-suppression no-node outdated rustfmt shellcheck shfmt statix test typos";

fn loaded(setting: &str) -> Result<Project, SettingError> {
	load(Path::new(SETTING), &|path| {
		Ok(match path.to_str() {
			Some(SETTING) => Some(setting.to_owned()),
			Some("dx/tool.conf") => Some(String::new()),
			_ => None,
		})
	})
}

fn required(name: &str) -> &'static str {
	match name {
		"nix-build" => "attribute = [\"default\"]\n",
		"pattern" => "pattern = \"dbg!\"\n",
		_ => "",
	}
}

fn refusal(setting: &str) -> String {
	loaded(setting).unwrap_err().to_string()
}

fn table(name: &str, line: &str) -> String {
	format!("[check.{name}]\n{option}{line}\n", option = required(name))
}

#[test]
fn every_preset_loads_from_a_setting_file() {
	let setting = preset_list()
		.iter()
		.map(|preset| table(preset.name, ""))
		.collect::<Vec<_>>()
		.join("\n");

	assert_eq!(
		loaded(&setting).unwrap().check_list.len(),
		preset_list().len()
	);
}

#[test]
fn argument_and_config_load_only_where_the_preset_takes_them() {
	for preset in preset_list() {
		let request = Request::default().with_required(preset);
		let plain = request.build(preset.name);
		for (key, line, tuned) in [
			(
				"argument",
				"argument = [\"--given\"]",
				request.clone().argument(&["--given"]),
			),
			(
				"config",
				"config = \"dx/tool.conf\"",
				request.config("dx/tool.conf"),
			),
		] {
			let setting = table(preset.name, line);

			assert_eq!(
				loaded(&setting).is_ok(),
				plain != tuned.build(preset.name),
				"{key} of {name}",
				name = preset.name
			);
		}
	}
}

#[test]
fn wrong_option_is_shown_at_its_line() {
	insta::assert_snapshot!(
		[
			refusal("[check.file-size]\nstage = \"commit\"\nlimit = \"300\"\n"),
			refusal("[check.rustfmt]\nedition = 2024\n"),
			refusal("[check.nix-build]\n"),
		]
		.join("\n"),
		@r#"
	check.toml:3:9: key 'limit' must be an integer over 0, not "300"
	check.toml:2:11: key 'edition' must be one of "2015", "2018", "2021", "2024", not 2024
	check.toml:1:8: key 'attribute' is required: a list of flake outputs such as ["default"]
	"#
	);
}

#[test]
fn first_setting_of_a_rust_repository_holds_what_it_can_run() {
	let path_list = [
		"Cargo.toml",
		"crate/app/Cargo.toml",
		"deny.toml",
		"flake.nix",
		"script/run.sh",
		"src/main.rs",
	]
	.map(Path::new);

	insta::assert_snapshot!(
		initial_file(&path_list, &|_| None, &|program| program != "cargo-deny").text,
		@r#"
	preset = [
		"merge-conflict",
		"private-key",
		"syntax",
		"typos",
		"shellcheck",
		"shfmt",
		"deadnix",
		"statix",
		"nixfmt",
		"nix-flake",
		"outdated",
	]

	[check.rustfmt]

	[check.clippy]

	[check.test]
	"#
	);
}

#[test]
fn cargo_is_not_proposed_without_a_manifest_at_the_root() {
	let text = initial_file(&[Path::new("tool/app/Cargo.toml")], &|_| None, &|program| {
		program.starts_with("cargo")
	})
	.text;

	assert!(!text.contains("clippy") && !text.contains("test"), "{text}");
}

#[test]
fn repository_that_runs_hooks_of_its_own_is_proposed_the_same_checks_and_loads() {
	let path_list = [
		"Cargo.lock",
		"Cargo.toml",
		"crate/ui/src/lib.rs",
		"dx/hook/ascii-only.bash",
		"dx/hook/file-size.bash",
		"dx/hook/no-comment.bash",
		"dx/hook/no-lint-suppression.bash",
		"dx/hook/no-node.bash",
		"dx/rust/deny.toml",
		"dx/rust/nextest.toml",
		"flake.nix",
	]
	.map(Path::new);
	let read = |path: &Path| match path.to_str() {
		Some("Cargo.toml") => Some("[package]\nname = \"a\"\nedition = \"2024\"\n".to_owned()),
		_ => path_list.contains(&path).then(String::new),
	};
	let text = initial_file(&path_list, &read, &|_| true).text;
	let project = load(Path::new(SETTING), &|path| {
		Ok(if path == Path::new(SETTING) {
			Some(text.clone())
		} else {
			read(path)
		})
	})
	.unwrap();

	assert_eq!(project.warning_list, [""; 0]);
	for name in WANTED.split(' ') {
		assert!(
			project.check_list.iter().any(|check| check.name == name),
			"{name} in {text}"
		);
	}
}
