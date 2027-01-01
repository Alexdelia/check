const CARGO: &[&str] = &["/Cargo.toml"];
const DENY: &[&str] = &[".deny.toml", "deny.toml"];
const DENY_PLACE: &[&str] = &["/.cargo/deny.toml", "/.deny.toml", "/deny.toml"];
const EVERY_FILE: &[&str] = &["**"];
const NIX: &[&str] = &["*.nix"];
const PYTHON: &[&str] = &["*.ipynb", "*.py", "*.pyi", "*.pyw"];
const TOMBI: &[&str] = &[".tombi.toml", "tombi.toml"];
const YAMLFMT: &[&str] = &[
	".yamlfmt",
	".yamlfmt.yaml",
	".yamlfmt.yml",
	"yamlfmt.yaml",
	"yamlfmt.yml",
];
const YAMLLINT: &[&str] = &[
	".yamllint",
	".yamllint.yaml",
	".yamllint.yml",
	"yamllint.yaml",
	"yamllint.yml",
];

pub(crate) const SIGN_LIST: &[PresetSign] = &[
	sign("ascii-only", &["ascii-only.bash", "ascii-only.sh"]),
	sign("file-size", &["file-size.bash", "file-size.sh"]),
	sign("merge-conflict", EVERY_FILE),
	sign("no-comment", &["no-comment.bash", "no-comment.sh"]),
	sign(
		"no-lint-suppression",
		&["no-lint-suppression.bash", "no-lint-suppression.sh"],
	),
	sign("no-node", &["no-node.bash", "no-node.sh"]),
	sign("no-unsafe", &["no-unsafe.bash", "no-unsafe.sh"]),
	sign("private-key", EVERY_FILE),
	sign("syntax", &["*.json", "*.toml"]),
	sign("typos", EVERY_FILE),
	sign("gitleaks", &[".gitleaks.toml", ".gitleaksignore"]),
	sign("shellcheck", &["*.bash", "*.sh"]),
	sign("shfmt", &["*.bash", "*.sh"]),
	sign("deadnix", NIX),
	sign("statix", NIX),
	sign("nixfmt", NIX),
	sign("nix-flake", &["/flake.nix"]),
	sign("rustfmt", &["*.rs"]),
	sign("clippy", CARGO),
	PresetSign {
		config: &["nextest.toml"],
		config_place: &["/.config/nextest.toml"],
		..sign("test", CARGO)
	},
	with_config("deny", DENY, DENY_PLACE),
	with_config("advisory", DENY, DENY_PLACE),
	sign("outdated", CARGO),
	sign("ruff", PYTHON),
	sign("ruff-format", PYTHON),
	sign("ty", PYTHON),
	sign(
		"biome",
		&[".biome.json", ".biome.jsonc", "biome.json", "biome.jsonc"],
	),
	sign("tombi", TOMBI),
	sign("tombi-format", TOMBI),
	sign("taplo-format", &[".taplo.toml", "taplo.toml"]),
	with_config(
		"yamllint",
		YAMLLINT,
		&["/.yamllint", "/.yamllint.yaml", "/.yamllint.yml"],
	),
	with_config(
		"yamlfmt",
		YAMLFMT,
		&[
			"/.yamlfmt",
			"/.yamlfmt.yaml",
			"/.yamlfmt.yml",
			"/yamlfmt.yaml",
			"/yamlfmt.yml",
		],
	),
	sign("stylua", &["*.lua", "*.luau"]),
	sign("hadolint", &["*.Dockerfile", "Containerfile", "Dockerfile"]),
	sign(
		"actionlint",
		&["/.github/workflows/*.yaml", "/.github/workflows/*.yml"],
	),
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct PresetSign {
	pub config: &'static [&'static str],
	pub config_place: &'static [&'static str],
	pub file: &'static [&'static str],
	pub preset: &'static str,
}

pub(crate) const fn sign(preset: &'static str, file: &'static [&'static str]) -> PresetSign {
	PresetSign {
		config: &[],
		config_place: &[],
		file,
		preset,
	}
}

const fn with_config(
	preset: &'static str,
	config: &'static [&'static str],
	config_place: &'static [&'static str],
) -> PresetSign {
	PresetSign {
		config,
		config_place,
		..sign(preset, config)
	}
}
