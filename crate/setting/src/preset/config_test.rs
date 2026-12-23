use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::preset::test_support::Request;
use crate::{Kind, PresetInput, preset_list};

const WITH_CONFIG: [&str; 19] = [
	"actionlint",
	"advisory",
	"biome",
	"biome-format",
	"coverage",
	"deny",
	"gitleaks",
	"hadolint",
	"ruff",
	"ruff-format",
	"rustfmt",
	"shellcheck",
	"statix",
	"stylua",
	"taplo-format",
	"test",
	"ty",
	"typos",
	"yamlfmt",
];

fn input_path(path: &str) -> Option<String> {
	PresetInput {
		argument: None,
		config: Some(Path::new(path)),
		directory: Path::new(""),
		option_map: &BTreeMap::new(),
		read: &|_| None,
	}
	.config_argument()
}

#[test]
fn config_changes_the_presets_that_take_one_and_no_other() {
	for preset in preset_list() {
		let request = Request::default().with_required(preset);
		let plain = request.build(preset.name);
		let tuned = request.config("dx/tool.conf").build(preset.name);
		let takes = WITH_CONFIG.contains(&preset.name) || preset.name == "yamllint";

		assert_eq!(plain != tuned, takes, "{name}", name = preset.name);
	}
}

#[test]
fn config_is_an_argument_and_an_input() {
	for preset in preset_list() {
		let built = Request::default()
			.with_required(preset)
			.config("dx/tool.conf")
			.build(preset.name)
			.unwrap();
		let (argv, path_list) = match built {
			Kind::Command(command) => (command.argv, command.config_path_list),
			Kind::Format(format) => (format.argv, format.config_path_list),
			Kind::Policy(_) | Kind::Test(_) => continue,
		};
		let given = argv.contains(&"{root}/dx/tool.conf".to_owned());

		assert_eq!(given, path_list == [PathBuf::from("dx/tool.conf")]);
	}
}

#[test]
fn config_of_a_check_is_used_by_its_fix_too() {
	for name in ["biome", "ruff", "statix", "typos"] {
		let fix = Request::default()
			.config("dx/tool.conf")
			.command(name)
			.fix
			.unwrap();

		assert!(fix.contains(&"{root}/dx/tool.conf".to_owned()), "{name}");
	}
}

#[test]
fn config_argument_starts_at_the_root_unless_absolute() {
	assert_eq!(input_path("dx/a.toml").as_deref(), Some("{root}/dx/a.toml"));
	assert_eq!(
		input_path("/nix/store/x/a.toml").as_deref(),
		Some("/nix/store/x/a.toml")
	);
}

#[test]
fn preset_input_shows_what_it_holds() {
	let input = PresetInput {
		argument: None,
		config: Some(Path::new("a.toml")),
		directory: Path::new("crate"),
		option_map: &BTreeMap::new(),
		read: &|_| None,
	};

	assert_eq!(
		format!("{input:?}"),
		"PresetInput { argument: None, config: Some(\"a.toml\"), directory: \"crate\", option_map: {}, .. }"
	);
}

#[test]
fn gitleaks_gets_the_config_it_does_not_look_for() {
	let found = Request::default()
		.file(".gitleaks.toml", "")
		.command("gitleaks");
	let nested = Request::default()
		.directory("app/web")
		.file("app/.gitleaks.toml", "")
		.command("gitleaks");
	let given = Request::default()
		.config("dx/gitleaks.toml")
		.file(".gitleaks.toml", "")
		.command("gitleaks");
	let absent = Request::default().command("gitleaks");

	assert!(found.argv.contains(&"{root}/.gitleaks.toml".to_owned()));
	assert_eq!(found.config_path_list, [PathBuf::from(".gitleaks.toml")]);
	assert!(
		nested
			.argv
			.contains(&"{root}/app/.gitleaks.toml".to_owned())
	);
	assert!(given.argv.contains(&"{root}/dx/gitleaks.toml".to_owned()));
	assert!(!given.argv.contains(&"{root}/.gitleaks.toml".to_owned()));
	assert!(!absent.argv.contains(&"--config".to_owned()));
}

#[test]
fn config_that_the_tool_would_ignore_silently_is_an_error() {
	let broken = "a = 1\nb = = 2\n";

	insta::assert_snapshot!(
		[
			("statix", "statix.toml"),
			("taplo-format", ".taplo.toml"),
			("taplo-format", "taplo.toml"),
			("rustfmt", "Cargo.toml"),
		]
		.map(|(name, path)| {
			Request::default()
				.file(path, broken)
				.build(name)
				.unwrap_err()
		})
		.join("\n"),
		@"
	statix.toml:2: extra `=`, expected nothing
	.taplo.toml:2: extra `=`, expected nothing
	taplo.toml:2: extra `=`, expected nothing
	Cargo.toml:2: extra `=`, expected nothing
	"
	);
	let given = Request::default().config("dx/statix.toml");
	let refused = given
		.clone()
		.file("dx/statix.toml", broken)
		.build("statix")
		.unwrap_err();
	let used = given
		.file("dx/statix.toml", "")
		.file("statix.toml", broken)
		.command("statix");

	assert!(refused.starts_with("dx/statix.toml:2: "), "{refused}");
	assert!(used.argv.contains(&"{root}/dx/statix.toml".to_owned()));
}

#[test]
fn config_of_a_wrong_shape_that_the_tool_would_ignore_silently_is_an_error() {
	let refusal = |name: &str, path: &str, text: &str| {
		Request::default()
			.file(path, text)
			.build(name)
			.map_or_else(|cause| cause, |_| format!("accepted: {text}"))
	};
	let statix = [
		"disabled = \"bool_comparison\"\n",
		"disabled = [1]\n",
		"\nignore = \"x\"\n",
	]
	.map(|text| refusal("statix", "statix.toml", text));
	let taplo = [
		"[formatting]\ncolumn_width = \"x\"\n",
		"[formatting]\ncolumn_width = -1\n",
		"[formatting]\nalign_entries = 1\n",
		"exclude = 1\n",
		"other = 1\n",
		"[[rule]]\nkey = [\"a\"]\n",
		"[rule]\nname = \"a\"\n",
		"[plugins]\na = 1\n",
		"[schema]\nurl = \"nope\"\n",
	]
	.map(|text| refusal("taplo-format", "taplo.toml", text));

	insta::assert_snapshot!([statix.join("\n"), taplo.join("\n")].join("\n"), @r#"
	statix.toml:1: invalid type: string "bool_comparison", expected a sequence
	statix.toml:1: invalid type: integer `1`, expected a string
	statix.toml:2: invalid type: string "x", expected a sequence
	taplo.toml:2: invalid type: string "x", expected usize
	taplo.toml:2: invalid value: integer `-1`, expected usize
	taplo.toml:2: invalid type: integer `1`, expected a boolean
	taplo.toml:1: invalid type: integer `1`, expected a sequence
	taplo.toml:1: unknown field `other`, expected one of `exclude`, `formatting`, `include`, `plugins`, `rule`, `schema`
	taplo.toml:2: unknown field `key`, expected one of `exclude`, `formatting`, `include`, `keys`, `name`, `schema`
	taplo.toml:1: invalid type: map, expected a sequence
	taplo.toml:2: invalid type: integer `1`, expected a map
	taplo.toml:2: "nope" is no absolute URL
	"#);
}

#[test]
fn config_the_tool_accepts_is_accepted() {
	let statix = "disabled = [\"bool_comparison\"]\nignore = [\"a.nix\"]\nnix_version = 2\n";
	let taplo = concat!(
		"include = [\"**/*.toml\"]\nexclude = []\n",
		"[formatting]\ncolumn_width = 100\nindent_string = \"\\t\"\nunknown = 1\n",
		"[[rule]]\nname = \"a\"\nkeys = [\"b\"]\n[rule.formatting]\nreorder_keys = true\n",
		"[schema]\nenabled = false\nurl = \"https://example.com/a.json\"\n",
		"[plugins.lsp]\nenabled = true\n",
	);

	for (name, path, text) in [
		("statix", "statix.toml", statix),
		("taplo-format", "taplo.toml", taplo),
	] {
		let built = Request::default().file(path, text).build(name);

		assert!(built.is_ok(), "{built:?}");
	}
}
