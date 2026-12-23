use std::path::Path;

use crate::preset::test_support::found;
use crate::{FileRule, Preset, PresetUnit, preset_list};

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
		drop(FileRule::new(&owned(preset.detect), &[]).unwrap());
	}
}

#[test]
fn cargo_reads_every_file_but_the_prose() {
	for path in [
		"Cargo.lock",
		"README.md",
		"clippy.toml",
		"crate/app/README.md",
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
	}
	for path in [
		".envrc",
		".github/workflows/ci.yml",
		".gitignore",
		"LICENSE",
		"LICENSE-MIT",
		"check.toml",
		"crate/app/CHANGELOG.md",
		"doc/guide.md",
	] {
		assert!(!selects("clippy", path), "{path}");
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
		assert_eq!(
			found(name).detect,
			["/.cargo/deny.toml", "/.deny.toml", "/deny.toml"]
		);
	}
}

#[test]
fn python_lint_judges_the_project_since_a_module_changes_the_import_order_of_another() {
	assert_eq!(found("ruff").unit, PresetUnit::Project);
	for path in [
		".gitignore",
		"app/.ruff.toml",
		"app/main.py",
		"doc/guide.md",
		"helper.pyi",
		"pyproject.toml",
		"ruff.toml",
	] {
		assert!(selects("ruff", path), "{path}");
	}
	assert!(!selects("ruff", "src/main.rs"));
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
fn trailing_space_of_a_patch_is_kept() {
	assert!(!selects("trailing-space", "nix/fix.patch"));
	assert!(selects("trailing-space", "nix/fix.nix"));
}

#[test]
fn binary_file_is_judged_by_name_and_size() {
	for preset in preset_list() {
		if preset.program.is_none() {
			assert_eq!(
				preset.file.text,
				!["large-file", "no-node"].contains(&preset.name),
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
		["bash", "dash", "ksh", "sh"]
	);
	assert_eq!(found("ruff").file.shebang, ["python", "python3"]);
	assert!(selects("shfmt", ".envrc"));
	assert!(!selects("shellcheck", ".envrc"));
}

#[test]
fn one_formatter_is_proposed_per_kind_of_file() {
	for name in [
		"coverage",
		"doctest",
		"machete",
		"nix-build",
		"outdated",
		"pattern",
	] {
		assert!(found(name).detect.is_empty(), "{name}");
	}
	assert!(!found("taplo-format").detect.contains(&"*.toml"));
	assert!(!found("tombi-format").detect.contains(&"*.toml"));
	assert_eq!(found("test").detect, ["/Cargo.toml"]);
}

#[test]
fn only_3_policies_are_proposed() {
	let proposed: Vec<&str> = preset_list()
		.iter()
		.filter(|preset| preset.program.is_none() && !preset.detect.is_empty())
		.map(|preset| preset.name)
		.collect();

	assert_eq!(proposed, ["merge-conflict", "private-key", "syntax"]);
}
