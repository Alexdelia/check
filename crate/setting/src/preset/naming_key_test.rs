use std::path::{Path, PathBuf};

use crate::preset::test_support::{Request, found};
use crate::{FileRule, Kind, PresetUnit, preset_list};

const NO_KEY: &[NamingKey] = &[];
const BIOME_EXTEND: NamingKey = key(
	"extends",
	("biome.json", "{ \"extends\": [\"./dx/base.json\"] }"),
	"dx/base.json",
);
const CARGO_PATH: NamingKey = key(
	"dependencies.*.path, lib.path, bench.path, ..",
	("Cargo.toml", "[dependencies]\na.path = \"crate/a\"\n"),
	"crate/a/src/lib.rs",
);
const CLARIFIED_LICENSE: NamingKey = key(
	"licenses.clarify.license-files.path",
	(
		"deny.toml",
		"[[licenses.clarify]]\nlicense-files = [{ path = \"terms.txt\", hash = 1 }]\n",
	),
	"terms.txt",
);
const LICENSE_FILE: NamingKey = key(
	"package.license-file, workspace.package.license-file",
	("Cargo.toml", "[package]\nlicense-file = \"terms.txt\"\n"),
	"terms.txt",
);
const NIX_PATH: NamingKey = key(
	"any path literal",
	("flake.nix", "import ./dx/a.nix"),
	"dx/a.nix",
);
const RUFF_EXTEND: NamingKey = key(
	"extend, tool.ruff.extend",
	("ruff.toml", "extend = \"dx/base.toml\"\n"),
	"dx/base.toml",
);
const TOMBI_CATALOG: NamingKey = key(
	"schema.catalog.path, schema.catalog.paths",
	("tombi.toml", "schema.catalog.paths = [\"dx/a.json\"]\n"),
	"dx/a.json",
);
const TOMBI_DIRECTIVE: NamingKey = key("#:schema", ("a.toml", "#:schema dx/a.json\n"), "dx/a.json");
const TOMBI_EXTEND: NamingKey = key(
	"extends",
	("tombi.toml", "extends = [\"dx/tombi.toml\"]\n"),
	"dx/tombi.toml",
);
const TOMBI_SCHEMA: NamingKey = key(
	"schemas.path",
	("tombi.toml", "[[schemas]]\npath = \"dx/a.json\"\n"),
	"dx/a.json",
);

const PRESET_KEY_LIST: &[(&str, &[NamingKey])] = &[
	("ascii-only", NO_KEY),
	("byte-order-mark", NO_KEY),
	("executable", NO_KEY),
	("file-name", NO_KEY),
	("line-ending", NO_KEY),
	("link", NO_KEY),
	("sorted", NO_KEY),
	("commit-message", NO_KEY),
	("file-size", NO_KEY),
	("final-newline", NO_KEY),
	("large-file", NO_KEY),
	("merge-conflict", NO_KEY),
	("no-comment", NO_KEY),
	("no-lint-suppression", NO_KEY),
	("no-node", NO_KEY),
	("no-unsafe", NO_KEY),
	("pattern", NO_KEY),
	("private-key", NO_KEY),
	("syntax", NO_KEY),
	("trailing-space", NO_KEY),
	("typos", NO_KEY),
	(
		"gitleaks",
		&[key(
			"extend.path",
			(".gitleaks.toml", "[extend]\npath = \"dx/base.toml\"\n"),
			"dx/base.toml",
		)],
	),
	(
		"shellcheck",
		&[key(
			"external-sources, source-path",
			(".shellcheckrc", "external-sources=true\n"),
			"lib.inc",
		)],
	),
	("shfmt", NO_KEY),
	("deadnix", NO_KEY),
	("statix", NO_KEY),
	("nixfmt", NO_KEY),
	("nix-build", &[NIX_PATH]),
	("nix-flake", &[NIX_PATH]),
	("rustfmt", NO_KEY),
	("clippy", &[CARGO_PATH]),
	("test", &[CARGO_PATH]),
	("coverage", &[CARGO_PATH]),
	("doctest", &[CARGO_PATH]),
	("rustdoc", &[CARGO_PATH]),
	("deny", &[CLARIFIED_LICENSE, LICENSE_FILE]),
	("advisory", &[CLARIFIED_LICENSE, LICENSE_FILE]),
	("outdated", NO_KEY),
	("machete", NO_KEY),
	("ruff", &[RUFF_EXTEND]),
	("ruff-format", &[RUFF_EXTEND]),
	(
		"ty",
		&[key(
			"environment.extra-paths, environment.typeshed, src.root",
			("ty.toml", "environment.extra-paths = [\"stub\"]\n"),
			"stub/a.pyi",
		)],
	),
	(
		"biome",
		&[
			BIOME_EXTEND,
			key(
				"plugins, overrides.plugins",
				("biome.json", "{ \"plugins\": [\"./rule.grit\"] }"),
				"rule.grit",
			),
			key(
				"linter.domains, linter.rules",
				(
					"biome.json",
					"{ \"linter\": { \"domains\": { \"project\": \"all\" } } }",
				),
				"b.js",
			),
		],
	),
	("biome-format", &[BIOME_EXTEND]),
	(
		"tombi",
		&[TOMBI_CATALOG, TOMBI_DIRECTIVE, TOMBI_EXTEND, TOMBI_SCHEMA],
	),
	(
		"tombi-format",
		&[TOMBI_CATALOG, TOMBI_DIRECTIVE, TOMBI_EXTEND, TOMBI_SCHEMA],
	),
	("taplo-format", NO_KEY),
	(
		"yamllint",
		&[
			key(
				"extends",
				(".yamllint", "extends: dx/base.yaml\n"),
				"dx/base.yaml",
			),
			key(
				"ignore-from-file, rules.*.ignore-from-file",
				(".yamllint", "ignore-from-file: .lintignore\n"),
				".lintignore",
			),
		],
	),
	("yamlfmt", NO_KEY),
	("stylua", NO_KEY),
	("hadolint", NO_KEY),
	(
		"actionlint",
		&[key(
			"jobs.*.steps.run",
			(".github/workflows/a.yml", "run: . ./lib.inc\n"),
			"lib.inc",
		)],
	),
];

struct NamingKey {
	key: &'static str,
	named: &'static str,
	path: &'static str,
	text: &'static str,
}

const fn key(
	key: &'static str,
	(path, text): (&'static str, &'static str),
	named: &'static str,
) -> NamingKey {
	NamingKey {
		key,
		named,
		path,
		text,
	}
}

fn config_path_list(kind: Kind) -> Vec<PathBuf> {
	match kind {
		Kind::Command(command) => command.config_path_list,
		Kind::Format(format) => format.config_path_list,
		Kind::Policy(_) | Kind::Test(_) => Vec::new(),
	}
}

fn reads(name: &str, naming: &NamingKey) -> bool {
	let preset = found(name);
	let request = Request::default()
		.with_required(preset)
		.file(naming.path, naming.text)
		.file(naming.named, "")
		.listed();
	let named = Path::new(naming.named);
	let owned =
		|list: &[&str]| -> Vec<String> { list.iter().map(|&text| text.to_owned()).collect() };
	let selects = |include: &[String], exclude: &[&str]| {
		!include.is_empty()
			&& FileRule::new(include, &owned(exclude))
				.unwrap()
				.selects(named)
	};
	config_path_list(request.build(name).unwrap()).contains(&named.to_path_buf())
		|| selects(&request.reach(name).input_list, &[])
		|| (preset.unit == PresetUnit::Project
			&& selects(&owned(preset.file.include), preset.file.exclude))
}

#[test]
fn every_preset_says_which_keys_name_another_file() {
	let mut known: Vec<&str> = PRESET_KEY_LIST.iter().map(|&(name, _)| name).collect();
	known.sort_unstable();
	let name_list: Vec<&str> = preset_list().iter().map(|preset| preset.name).collect();

	assert_eq!(known, name_list);
}

#[test]
fn file_named_by_a_configuration_is_an_input() {
	for (name, key_list) in PRESET_KEY_LIST {
		for naming in *key_list {
			assert!(reads(name, naming), "{key} of {name}", key = naming.key);
		}
	}
}
