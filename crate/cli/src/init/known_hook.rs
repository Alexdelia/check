const HOOK_LIST: [(&str, &str); 38] = [
	("actionlint", "actionlint"),
	("biome-check", "biome check"),
	("biome-format", "biome format"),
	("cargo-check", "cargo check"),
	("cargo-deny", "cargo deny check"),
	("cargo-machete", "cargo-machete"),
	("check-added-large-files", "large-file"),
	("check-json", "syntax"),
	("check-merge-conflict", "merge-conflict"),
	("check-toml", "syntax"),
	("clippy", "cargo clippy"),
	("deadnix", "deadnix"),
	("detect-private-key", "private-key"),
	("end-of-file-fixer", "final-newline"),
	("fmt", "cargo fmt"),
	("gitleaks", "gitleaks"),
	("hadolint", "hadolint"),
	("nixfmt", "nixfmt"),
	("nixfmt-rfc-style", "nixfmt"),
	("ruff", "ruff check"),
	("ruff-check", "ruff check"),
	("ruff-format", "ruff format"),
	("rustfmt", "rustfmt"),
	("shellcheck", "shellcheck"),
	("shfmt", "shfmt"),
	("shfmt-src", "shfmt"),
	("statix", "statix check"),
	("stylua", "stylua"),
	("stylua-github", "stylua"),
	("taplo-format", "taplo format"),
	("tombi-format", "tombi format"),
	("tombi-lint", "tombi lint"),
	("trailing-whitespace", "trailing-space"),
	("ty", "ty check"),
	("typos", "typos"),
	("yamlfmt", "yamlfmt"),
	("yamllint", "yamllint"),
	("yamllint-strict", "yamllint --strict"),
];
const PYTHON: &[&str] = &["pyi", "python"];
const TOOL_LIST: [(&str, KnownHook); 7] = [
	("black", KnownHook::of("black", &[], PYTHON)),
	("codespell", KnownHook::of("codespell", &[], &[])),
	("flake8", KnownHook::of("flake8", &[], &["python"])),
	(
		"isort",
		KnownHook::of("isort", &["--filter-files"], &["cython", "pyi", "python"]),
	),
	(
		"mypy",
		KnownHook::of(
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
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct KnownHook {
	pub argument_list: &'static [&'static str],
	pub entry: &'static str,
	pub type_list: &'static [&'static str],
}

impl KnownHook {
	pub(crate) fn find(id: &str) -> Option<Self> {
		let preset = HOOK_LIST
			.iter()
			.find(|&&(known, _)| known == id)
			.map(|&(_, entry)| Self::of(entry, &[], &[]));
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
			type_list,
		}
	}
}
