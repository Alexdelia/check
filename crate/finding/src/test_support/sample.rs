pub(crate) const BIOME_JSON: &[u8] = include_bytes!("sample/biome.json");
pub(crate) const BIOME_SARIF: &[u8] = include_bytes!("sample/biome.sarif");
pub(crate) const CARGO_CONFIG_PATH: &[u8] = include_bytes!("sample/cargo-config-path.jsonl");
pub(crate) const CARGO_DENY: &[u8] = include_bytes!("sample/cargo-deny.jsonl");
pub(crate) const CARGO_DENY_ADVISORY: &[u8] = include_bytes!("sample/cargo-deny-advisory.jsonl");
pub(crate) const CARGO_DENY_CONFIG: &[u8] = include_bytes!("sample/cargo-deny-config.jsonl");
pub(crate) const CARGO_LINK: &[u8] = include_bytes!("sample/cargo-link.jsonl");
pub(crate) const CARGO_LINT: &[u8] = include_bytes!("sample/cargo-lint.jsonl");
pub(crate) const CARGO_MACRO: &[u8] = include_bytes!("sample/cargo-macro.jsonl");
pub(crate) const CARGO_MANIFEST_KEY: &[u8] = include_bytes!("sample/cargo-manifest-key.jsonl");
pub(crate) const CARGO_OUTDATED: &[u8] = include_bytes!("sample/cargo-outdated.jsonl");
pub(crate) const CARGO_TYPE: &[u8] = include_bytes!("sample/cargo-type.jsonl");
pub(crate) const CHECKOV_JSON: &[u8] = include_bytes!("sample/checkov.json");
pub(crate) const HADOLINT_SARIF: &[u8] = include_bytes!("sample/hadolint.sarif");
pub(crate) const LYCHEE_JSON: &[u8] = include_bytes!("sample/lychee.json");
pub(crate) const RUFF_JSON: &[u8] = include_bytes!("sample/ruff.json");
pub(crate) const RUFF_SARIF: &[u8] = include_bytes!("sample/ruff.sarif");
pub(crate) const SEMGREP_JSON: &[u8] = include_bytes!("sample/semgrep.json");
pub(crate) const SQLFLUFF_JSON: &[u8] = include_bytes!("sample/sqlfluff.json");
pub(crate) const STATIX_JSON: &[u8] = include_bytes!("sample/statix.json");
pub(crate) const TRIVY_JSON: &[u8] = include_bytes!("sample/trivy.json");

pub(crate) const DEFAULT_LIST: &[(&str, &str)] = &[
	("actionlint", include_str!("sample/default/actionlint.txt")),
	("bandit", include_str!("sample/default/bandit.txt")),
	("bash", include_str!("sample/default/bash.txt")),
	("black", include_str!("sample/default/black.txt")),
	(
		"check-jsonschema",
		include_str!("sample/default/check-jsonschema.txt"),
	),
	("codespell", include_str!("sample/default/codespell.txt")),
	("deadnix", include_str!("sample/default/deadnix.txt")),
	("flake8", include_str!("sample/default/flake8.txt")),
	(
		"hadolint-gnu",
		include_str!("sample/default/hadolint-gnu.txt"),
	),
	("hadolint", include_str!("sample/default/hadolint.txt")),
	("isort", include_str!("sample/default/isort.txt")),
	("lychee", include_str!("sample/default/lychee.txt")),
	("make", include_str!("sample/default/make.txt")),
	(
		"markdownlint-cli2",
		include_str!("sample/default/markdownlint-cli2.txt"),
	),
	(
		"markdownlint",
		include_str!("sample/default/markdownlint.txt"),
	),
	("mdformat", include_str!("sample/default/mdformat.txt")),
	("mypy", include_str!("sample/default/mypy.txt")),
	("nixfmt", include_str!("sample/default/nixfmt.txt")),
	("py-compile", include_str!("sample/default/py-compile.txt")),
	("pylint", include_str!("sample/default/pylint.txt")),
	(
		"pyright-json",
		include_str!("sample/default/pyright-json.txt"),
	),
	("pyright", include_str!("sample/default/pyright.txt")),
	(
		"python-yaml",
		include_str!("sample/default/python-yaml.txt"),
	),
	(
		"ruff-format",
		include_str!("sample/default/ruff-format.txt"),
	),
	("ruff", include_str!("sample/default/ruff.txt")),
	("rumdl", include_str!("sample/default/rumdl.txt")),
	("shellcheck", include_str!("sample/default/shellcheck.txt")),
	("shfmt", include_str!("sample/default/shfmt.txt")),
	("statix", include_str!("sample/default/statix.txt")),
	("taplo", include_str!("sample/default/taplo.txt")),
	("tombi", include_str!("sample/default/tombi.txt")),
	("ty", include_str!("sample/default/ty.txt")),
	("typos", include_str!("sample/default/typos.txt")),
	("unittest", include_str!("sample/default/unittest.txt")),
	("vulture", include_str!("sample/default/vulture.txt")),
	("xmllint", include_str!("sample/default/xmllint.txt")),
	("yamlfmt", include_str!("sample/default/yamlfmt.txt")),
	("yamllint", include_str!("sample/default/yamllint.txt")),
	(
		"zizmor-finding",
		include_str!("sample/default/zizmor-finding.txt"),
	),
	("zizmor", include_str!("sample/default/zizmor.txt")),
];
pub(crate) const DEFAULT_READING: &str = include_str!("sample/default_reading.txt");
