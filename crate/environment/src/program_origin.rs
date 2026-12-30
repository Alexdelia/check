const ORIGIN_LIST: [(&str, &str); 31] = [
	("actionlint", "https://github.com/rhysd/actionlint"),
	("biome", "https://biomejs.dev"),
	("cargo", RUST),
	("cargo-clippy", "rustup component add clippy"),
	("cargo-deny", "cargo install --locked cargo-deny"),
	("cargo-llvm-cov", "cargo install --locked cargo-llvm-cov"),
	("cargo-machete", "cargo install --locked cargo-machete"),
	("cargo-nextest", "cargo install --locked cargo-nextest"),
	("cargo-outdated", "cargo install --locked cargo-outdated"),
	("clippy-driver", "rustup component add clippy"),
	("deadnix", "https://github.com/astro/deadnix"),
	("gitleaks", "https://github.com/gitleaks/gitleaks"),
	("hadolint", "https://github.com/hadolint/hadolint"),
	("nix", "https://nixos.org/download"),
	("nixfmt", "https://github.com/NixOS/nixfmt"),
	("pyflakes", "uv tool install pyflakes"),
	("ruff", "uv tool install ruff"),
	("rustc", RUST),
	("rustdoc", RUST),
	("rustfmt", "rustup component add rustfmt"),
	("shellcheck", "https://github.com/koalaman/shellcheck"),
	("shfmt", "https://github.com/mvdan/sh"),
	("statix", "https://github.com/oppiliappan/statix"),
	("stylua", "cargo install --locked stylua"),
	("taplo", "cargo install --locked taplo-cli"),
	("tombi", "uv tool install tombi"),
	("treefmt", "https://treefmt.com"),
	("ty", "uv tool install ty"),
	("typos", "cargo install --locked typos-cli"),
	("yamlfmt", "https://github.com/google/yamlfmt"),
	("yamllint", "uv tool install yamllint"),
];
const RUST: &str = "https://rustup.rs";

#[must_use]
pub fn program_origin(program: &str) -> Option<&'static str> {
	ORIGIN_LIST
		.iter()
		.find(|&&(known, _)| known == program)
		.map(|&(_, origin)| origin)
}
