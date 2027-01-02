use std::path::Path;

use crate::preset::test_support::{Request, found};
use crate::preset_sign::SIGN_LIST;
use crate::{FileRule, Kind, Preset, PresetUnit, cargo_code, preset, preset_list};

fn detected(name: &str) -> &'static [&'static str] {
	SIGN_LIST
		.iter()
		.find(|sign| sign.preset == name)
		.map_or(&[], |sign| sign.file)
}

fn owned(text_list: &[&str]) -> Vec<String> {
	text_list.iter().map(|&text| text.to_owned()).collect()
}

fn rule(preset: &Preset) -> FileRule {
	FileRule::new(&owned(preset.file.include), &owned(preset.file.exclude)).unwrap()
}

fn selects(name: &str, path: &str) -> bool {
	rule(found(name)).selects(Path::new(path))
}

#[test]
fn every_glob_compiles() {
	for preset in preset_list() {
		drop(rule(preset));
	}
	for sign in SIGN_LIST {
		assert!(preset(sign.preset).is_some(), "{sign:?}");
		drop(FileRule::new(&owned(sign.file), &[]).unwrap());
	}
}

#[test]
fn cargo_reads_every_file_but_the_prose() {
	for path in [
		"Cargo.lock",
		"clippy.toml",
		"crate/app/benches/sample.md",
		"crate/app/examples/sample.md",
		"crate/app/src/help.md",
		"crate/app/src/snapshots/a.snap",
		"crate/app/tests/case/a.md",
		"dx/format/treefmt.nix",
		"src/LICENSE",
		"tests/sample/.gitignore",
	] {
		assert!(selects("clippy", path), "{path}");
		assert!(cargo_code().selects(Path::new(path)), "{path}");
	}
	for path in [
		".envrc",
		".github/workflows/ci.yml",
		".gitignore",
		"LICENSE",
		"LICENSE-MIT",
		"README.md",
		"check.toml",
		"crate/app/CHANGELOG.md",
		"crate/app/README.md",
		"doc/guide.md",
	] {
		assert!(!selects("clippy", path), "{path}");
		assert!(!cargo_code().selects(Path::new(path)), "{path}");
	}
}

#[test]
fn dependency_check_reads_manifests_only() {
	for name in ["advisory", "deny", "machete", "outdated"] {
		assert!(selects(name, "Cargo.lock"), "{name}");
		assert!(selects(name, "crate/app/Cargo.toml"), "{name}");
		assert_eq!(selects(name, "src/main.rs"), name == "machete", "{name}");
	}
	for path in [".cargo/config.toml", "tool/.cargo/config.toml"] {
		assert!(selects("deny", path), "{path}");
		assert!(selects("outdated", path), "{path}");
	}
}

#[test]
fn every_configuration_file_of_cargo_deny_is_an_input() {
	for name in ["advisory", "deny"] {
		for path in [
			".cargo/deny.exceptions.toml",
			".cargo/deny.toml",
			".config/deny.exceptions.toml",
			".deny.exceptions.toml",
			".deny.toml",
			"deny.exceptions.toml",
			"deny.toml",
			"tool/app/deny.toml",
		] {
			assert!(selects(name, path), "{path}");
		}
		assert_eq!(detected(name), [".deny.toml", "deny.toml"]);
	}
}

#[test]
fn python_lint_judges_a_file_and_knows_when_a_module_appears() {
	assert_eq!(found("ruff").unit, PresetUnit::File);
	for path in ["app/main.py", "helper.pyi", "note.ipynb", "pyproject.toml"] {
		assert!(selects("ruff", path), "{path}");
	}
	for path in ["doc/guide.md", "ruff.toml", "src/main.rs"] {
		assert!(!selects("ruff", path), "{path}");
	}
	assert_eq!(Request::default().command("ruff").listing, ["**"]);
}

#[test]
fn nix_reads_every_file() {
	for name in ["nix-build", "nix-flake"] {
		assert!(selects(name, "flake.lock"));
		assert!(selects(name, "doc/guide.md"));
	}
}

#[test]
fn workflow_check_reads_the_local_actions() {
	assert!(selects("actionlint", ".github/workflows/ci.yml"));
	assert!(selects("actionlint", ".github/actions/setup/action.yml"));
	assert!(selects("actionlint", ".github/actionlint.yaml"));
	assert!(!selects("actionlint", ".github/dependabot.yml"));
	assert!(!selects("actionlint", "app/.github/workflows/ci.yml"));
}

#[test]
fn container_recipe_is_found_by_every_usual_name() {
	for path in [
		"Dockerfile",
		"app/Containerfile",
		"app/Dockerfile.dev",
		"web.Dockerfile",
		"web.dockerfile",
	] {
		assert!(selects("hadolint", path), "{path}");
	}
	assert!(!selects("hadolint", "Dockerfile.dockerignore"));
}

#[test]
fn patch_and_snapshot_stay_as_their_tool_wrote_them() {
	for name in ["final-newline", "trailing-space"] {
		for path in [
			"nix/fix.patch",
			"fix.diff",
			"src/snapshots/a.snap",
			"tests/__snapshots__/test_a.ambr",
			"testdata/help.golden",
			"a.test.js.snapshot",
		] {
			assert!(!selects(name, path), "{name} {path}");
		}
		assert!(selects(name, "nix/fix.nix"), "{name}");
	}
}

#[test]
fn space_that_is_a_value_of_a_table_is_kept() {
	for path in ["data/a.csv", "data/a.tsv"] {
		assert!(!selects("trailing-space", path), "{path}");
		assert!(selects("final-newline", path), "{path}");
	}
}

#[test]
fn content_a_policy_needs_as_text_is_the_one_its_preset_asks_for() {
	for preset in preset_list() {
		let built = Request::default().with_required(preset).build(preset.name);
		if let Ok(Kind::Policy(policy)) = built {
			assert_eq!(
				preset.file.text,
				policy.text_only(),
				"{name}",
				name = preset.name
			);
		}
	}
}

#[test]
fn script_without_extension_is_found_by_its_shebang() {
	assert_eq!(
		found("shellcheck").file.shebang,
		["ash", "bash", "bats", "dash", "ksh", "sh"]
	);
	assert_eq!(found("ruff").file.shebang, ["python", "python3"]);
	assert_eq!(
		found("shfmt").file.shebang,
		["ash", "bash", "bats", "dash", "ksh", "mksh", "sh"]
	);
	for kind in ["ash", "bash", "bats", "dash", "ksh", "sh"] {
		for name in ["shellcheck", "shfmt"] {
			assert!(selects(name, &format!("a/b.{kind}")), "{name} {kind}");
		}
	}
	assert!(selects("shfmt", "a.mksh"));
	assert!(!selects("shellcheck", "a.mksh"));
	assert!(selects("shfmt", ".envrc"));
	assert!(!selects("shellcheck", ".envrc"));
}

#[test]
fn one_formatter_is_proposed_per_kind_of_file() {
	for name in ["coverage", "doctest", "machete", "nix-build", "pattern"] {
		assert!(detected(name).is_empty(), "{name}");
	}
	assert!(!detected("taplo-format").contains(&"*.toml"));
	assert!(!detected("tombi-format").contains(&"*.toml"));
	assert_eq!(detected("test"), ["/Cargo.toml"]);
}

#[test]
fn only_policies_that_say_nothing_on_most_files_are_proposed() {
	let proposed: Vec<&str> = SIGN_LIST
		.iter()
		.filter(|sign| {
			found(sign.preset).program.is_none()
				&& sign.file.iter().any(|glob| !glob.contains(sign.preset))
		})
		.map(|sign| sign.preset)
		.collect();

	assert_eq!(proposed, ["merge-conflict", "private-key", "syntax"]);
	for name in [
		"ascii-only",
		"file-size",
		"no-comment",
		"no-lint-suppression",
		"no-node",
		"no-unsafe",
	] {
		let script = FileRule::new(&owned(detected(name)), &[]).unwrap();

		assert!(
			script.selects(Path::new(&format!("dx/hook/{name}.bash"))),
			"{name}"
		);
	}
}

#[test]
fn tool_that_walks_the_tree_reads_what_git_ignores() {
	for name in ["machete", "ty"] {
		assert!(selects(name, "app/.gitignore"), "{name}");
		assert!(selects(name, ".ignore"), "{name}");
		let home_config_list = Request::default().command(name).home_config_list;
		for path in ["$XDG_CONFIG_HOME/git/ignore", ".gitconfig"] {
			assert!(home_config_list.contains(&path.to_owned()), "{name}");
		}
	}
	assert_eq!(
		Request::default().format("shfmt").home_config_list,
		["$XDG_CONFIG_HOME/shfmt/editorconfig"]
	);
}

#[test]
fn every_kind_a_tool_judges_by_itself_is_selected() {
	for (name, kind_list) in [
		(
			"biome",
			"astro code-workspace grit html scss svelte vue webmanifest",
		),
		("biome-format", "astro html scss svelte vue"),
		("ruff", "ipynb py pyi pyw"),
		("ruff-format", "ipynb py pyi pyw"),
		("stylua", "lua luau"),
		("ty", "ipynb py pyi pyw"),
	] {
		for kind in kind_list.split(' ') {
			assert!(selects(name, &format!("a/b.{kind}")), "{name} {kind}");
		}
	}
}
