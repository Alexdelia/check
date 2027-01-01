const HOOK_LIST: [(&str, &str, &[&str]); 34] = [
	("actionlint", "actionlint", &[]),
	("biome-check", "biome check", &[]),
	("biome-format", "biome format", &[]),
	("cargo-check", "cargo check", &[]),
	("cargo-deny", "cargo deny check", &[]),
	("cargo-machete", "cargo-machete", &[]),
	("check-added-large-files", "large-file", &[]),
	("check-json", "syntax", &["json"]),
	("check-merge-conflict", "merge-conflict", &[]),
	("check-toml", "syntax", &["toml"]),
	("clippy", "cargo clippy", &[]),
	("deadnix", "deadnix", &["nix"]),
	("detect-private-key", "private-key", &[]),
	("end-of-file-fixer", "final-newline", &["text"]),
	("fmt", "cargo fmt", &["rust"]),
	("hadolint", "hadolint", &["dockerfile"]),
	("nixfmt", "nixfmt", &["nix"]),
	("nixfmt-rfc-style", "nixfmt", &["nix"]),
	("rustfmt", "rustfmt", &["rust"]),
	("shellcheck", "shellcheck", &["shell"]),
	("shfmt", "shfmt", &["shell"]),
	("shfmt-src", "shfmt", &["shell"]),
	("statix", "statix check", &["nix"]),
	("stylua", "stylua", &["lua"]),
	("stylua-github", "stylua", &["lua"]),
	("taplo-format", "taplo format", &["toml"]),
	("tombi-format", "tombi format", &["toml"]),
	("tombi-lint", "tombi lint", &["toml"]),
	("trailing-whitespace", "trailing-space", &["text"]),
	("ty", "ty check", &[]),
	("typos", "typos", &[]),
	("yamlfmt", "yamlfmt", &["yaml"]),
	("yamllint", "yamllint", &["yaml"]),
	("yamllint-strict", "yamllint --strict", &["yaml"]),
];
const NOTEBOOK_AND_PYTHON: &[&str] = &["jupyter", "pyi", "python"];
const PYTHON: &[&str] = &["pyi", "python"];
const SOURCE_LIST: [(&str, &[&str]); 2] = [
	("scop/pre-commit-shfmt", &["csh", "tcsh"]),
	("shellcheck-py/shellcheck-py", &["zsh"]),
];
const TOOL_LIST: [(&str, KnownHook); 11] = [
	("black", KnownHook::either("black", &[], PYTHON)),
	("codespell", KnownHook::of("codespell", &[], &[])),
	("flake8", KnownHook::of("flake8", &[], &["python"])),
	(
		"gitleaks",
		KnownHook {
			takes_file: false,
			..KnownHook::of("gitleaks", &[], &[])
		},
	),
	(
		"isort",
		KnownHook::either("isort", &["--filter-files"], &["cython", "pyi", "python"]),
	),
	(
		"mypy",
		KnownHook::either(
			"mypy",
			&["--ignore-missing-imports", "--scripts-are-modules"],
			PYTHON,
		),
	),
	(
		"prettier",
		KnownHook::of("prettier --write --ignore-unknown", &[], &[]),
	),
	("pyupgrade", KnownHook::of("pyupgrade", &[], &["python"])),
	(
		"ruff",
		KnownHook::either("ruff check", &[], NOTEBOOK_AND_PYTHON),
	),
	(
		"ruff-check",
		KnownHook::either("ruff check", &[], NOTEBOOK_AND_PYTHON),
	),
	(
		"ruff-format",
		KnownHook::either("ruff format", &[], NOTEBOOK_AND_PYTHON),
	),
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct KnownHook {
	pub argument_list: &'static [&'static str],
	pub entry: &'static str,
	pub takes_file: bool,
	pub type_list: &'static [&'static str],
	pub type_or_list: &'static [&'static str],
}

impl KnownHook {
	const fn either(
		entry: &'static str,
		argument_list: &'static [&'static str],
		type_or_list: &'static [&'static str],
	) -> Self {
		Self {
			type_or_list,
			..Self::of(entry, argument_list, &[])
		}
	}

	pub(crate) fn find(id: &str) -> Option<Self> {
		let preset = HOOK_LIST
			.iter()
			.find(|&&(known, _, _)| known == id)
			.map(|&(_, entry, type_list)| Self::of(entry, &[], type_list));
		preset.or_else(|| {
			TOOL_LIST
				.iter()
				.find(|&&(known, _)| known == id)
				.map(|&(_, hook)| hook)
		})
	}

	const fn of(
		entry: &'static str,
		argument_list: &'static [&'static str],
		type_list: &'static [&'static str],
	) -> Self {
		Self {
			argument_list,
			entry,
			takes_file: true,
			type_list,
			type_or_list: &[],
		}
	}
}

pub(super) fn excluded_type_list(name: &str) -> &'static [&'static str] {
	SOURCE_LIST
		.iter()
		.find(|&&(known, _)| name.ends_with(known))
		.map_or(&[], |&(_, type_list)| type_list)
}
