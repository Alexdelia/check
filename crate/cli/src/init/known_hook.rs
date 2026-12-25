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

pub(crate) fn known_entry(id: &str) -> Option<&'static str> {
	HOOK_LIST
		.iter()
		.find(|&&(known, _)| known == id)
		.map(|&(_, entry)| entry)
}
