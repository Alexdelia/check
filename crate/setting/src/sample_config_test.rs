use std::path::Path;

use crate::test_support::sample_load::load_repository;
use crate::{FILE_NAME, Kind, Listing, load_listed};

const MIXED: &str = r#"
preset = ["gitleaks", "typos", "ruff", "ty"]
timeout = "30m"

[check.no-comment]
exclude = ["*.yaml", "/crate/*/fixture/**"]

[check.biome]
command = ["biome", "check", "--reporter=sarif"]
file = ["*.js", "*.json"]
exclude = ["/secret/**"]
input = [".gitignore", "biome.json"]
fix = ["biome", "check", "--write"]
finding_exit = [1]
parser = "sarif"

[check.ruff-format]
input = ["/dx/ruff.toml"]

[check.yamlfmt]
argument = ["-formatter", "retain_line_breaks=true"]
exclude = ["/secret/**", ".sops.yaml"]

[check.nested-clippy]
preset = "clippy"
directory = "app/desktop"
input = ["/hook.nix", "!/app/desktop/target/**"]

[check.plugin]
command = ["claude", "plugin", "validate", "{variant}"]
input = ["/plugin/**"]
variant = [["plugin/one"], ["plugin/two"]]

[check.plugin-type]
command = ["tsc", "--project", "plugin/one"]
after = ["plugin"]
input = ["/plugin/one/**"]
stage = "push"

[check.model-test]
command = ["pytest", "-q"]
directory = "package/model"
input = ["/package/model/**", "/key/a.xkb"]

[check.model-test.env]
PYTHONDONTWRITEBYTECODE = "1"

[check.nix-output]
preset = "nix-build"
attribute = ["checks.x86_64-linux.bench"]
input = ["**", "!*.md", "!/check.toml"]
stage = "manual"
timeout = "1h"
"#;
const RUST_WORKSPACE: &str = r#"
preset = [
	"ascii-only", "file-size", "no-comment", "no-lint-suppression", "no-node", "typos",
	"nixfmt", "deadnix", "statix", "rustfmt", "shfmt", "tombi", "tombi-format", "ruff-format",
	"outdated",
]

[shell]
nix = true

[check.biome-format]
file = ["*.json", "*.jsonc", "*.ts", "*.tsx"]

[check.shellcheck]
argument = ["--shell=bash", "--enable=all"]

[check.yamlfmt]
config = "dx/yamlfmt.yaml"

[check.yamllint]
argument = ["--strict"]
config = "dx/yamllint.yaml"

[check.clippy]
argument = ["--workspace"]
variant = [[], ["--all-targets"]]

[check.facade-feature]
preset = "clippy"
argument = ["--package", "app", "--lib", "--no-default-features"]
variant = [["--features", "one"], ["--features", "two"]]

[check.coverage]
config = "dx/nextest.toml"
profile = "coverage"

[check.deny]
config = "dx/deny.toml"

[check.advisory]
config = "dx/deny.toml"

[check.workspace-lint]
preset = "nix-build"
attribute = ["checks.x86_64-linux.workspace-lint"]
input = [".clippy.toml", "Cargo.lock", "/dx/**", "/flake.lock", "/flake.nix"]
"#;

fn check_count(setting: &str) -> usize {
	let project = load_repository(&[
		(FILE_NAME, setting),
		(
			"Cargo.toml",
			"[package]\nname = \"app\"\nedition = \"2024\"\n",
		),
		("app/desktop/Cargo.toml", "[package]\nname = \"desktop\"\n"),
		("dx/deny.toml", ""),
		("dx/nextest.toml", ""),
		("dx/yamlfmt.yaml", ""),
		("dx/yamllint.yaml", ""),
	])
	.unwrap();
	assert_eq!(project.warning_list, Vec::<String>::new());
	project.check_list.len()
}

#[test]
fn setting_of_a_rust_workspace_loads() {
	assert_eq!(check_count(RUST_WORKSPACE), 25);
}

#[test]
fn setting_of_a_mixed_repository_loads() {
	assert_eq!(check_count(MIXED), 13);
}

#[test]
fn listing_gives_what_the_setting_file_alone_cannot_tell() {
	let content = |path: &Path| match path.to_str() {
		Some(FILE_NAME) => Some("[check.rustfmt]\n"),
		Some("Cargo.toml") => Some("[package]\nname = \"a\"\nedition = \"2024\"\n"),
		Some("tool/b/Cargo.toml") => Some("[package]\nname = \"b\"\nedition = \"2018\"\n"),
		_ => None,
	};
	let path_list = ["Cargo.toml", "tool/b/Cargo.toml"].map(Path::new);
	let project = load_listed(
		Path::new(FILE_NAME),
		&|path| Ok(content(path).map(str::to_owned)),
		&Listing {
			path_list: &path_list,
			read_list: &|wanted| {
				wanted
					.iter()
					.map(|path| Some(content(path)?.as_bytes().to_vec()))
					.collect()
			},
		},
	)
	.unwrap();
	let Kind::Format(format) = &project.check_list[0].kind else {
		panic!("rustfmt is no format");
	};
	assert_eq!(format.argv_group_list.len(), 1);
	assert_eq!(
		format.argv_group_list[0].directory.as_path(),
		Path::new("tool/b")
	);
}
