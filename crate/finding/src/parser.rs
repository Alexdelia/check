use crate::plain_text::plain_byte_list;
use crate::tool::{self, Output};
use crate::{Parsed, ToolOutput};

const NAME_LIST: &[&str] = &[
	"biome",
	"cargo",
	"cargo-deny",
	"cargo-machete",
	"cargo-outdated",
	"deadnix",
	"doctest",
	"gcc",
	"gitleaks",
	"hadolint",
	"path-list",
	"raw",
	"ruff",
	"rustfmt",
	"sarif",
	"shellcheck",
	"statix",
	"typos",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Parser {
	Biome,
	Cargo,
	CargoDeny,
	CargoMachete,
	CargoOutdated,
	Deadnix,
	Doctest,
	Gcc,
	Gitleaks,
	Hadolint,
	PathList,
	Pattern(String),
	#[default]
	Raw,
	Ruff,
	Rustfmt,
	Sarif,
	Shellcheck,
	Statix,
	Typos,
}

impl Parser {
	#[must_use]
	pub fn from_name(name: &str) -> Option<Self> {
		Some(match name {
			"biome" => Self::Biome,
			"cargo" => Self::Cargo,
			"cargo-deny" => Self::CargoDeny,
			"cargo-machete" => Self::CargoMachete,
			"cargo-outdated" => Self::CargoOutdated,
			"deadnix" => Self::Deadnix,
			"doctest" => Self::Doctest,
			"gcc" => Self::Gcc,
			"gitleaks" => Self::Gitleaks,
			"hadolint" => Self::Hadolint,
			"path-list" => Self::PathList,
			"raw" => Self::Raw,
			"ruff" => Self::Ruff,
			"rustfmt" => Self::Rustfmt,
			"sarif" => Self::Sarif,
			"shellcheck" => Self::Shellcheck,
			"statix" => Self::Statix,
			"typos" => Self::Typos,
			_ => return None,
		})
	}

	#[must_use]
	pub const fn name_list() -> &'static [&'static str] {
		NAME_LIST
	}

	#[must_use]
	pub fn parse(&self, output: ToolOutput<'_>) -> Parsed {
		let stderr = plain_byte_list(output.stderr);
		let stdout = plain_byte_list(output.stdout);
		let plain = Output {
			stderr: &stderr,
			stdout: &stdout,
		};
		match self.clone() {
			Self::Biome => tool::biome::parse(plain),
			Self::Cargo => tool::cargo::parse(plain),
			Self::CargoDeny => tool::cargo_deny::parse(plain),
			Self::CargoMachete => tool::cargo_machete::parse(plain),
			Self::CargoOutdated => tool::cargo_outdated::parse(plain),
			Self::Deadnix => tool::deadnix::parse(plain),
			Self::Doctest => tool::doctest::parse(plain),
			Self::Gcc => tool::gcc::parse(plain),
			Self::Gitleaks => tool::gitleaks::parse(plain),
			Self::Hadolint => tool::hadolint::parse(plain),
			Self::PathList => tool::path_list::parse(plain),
			Self::Pattern(pattern) => tool::pattern::parse(&pattern, plain),
			Self::Raw => tool::raw::parse(plain),
			Self::Ruff => tool::ruff::parse(plain),
			Self::Rustfmt => tool::rustfmt::parse(plain),
			Self::Sarif => tool::sarif::parse(plain),
			Self::Shellcheck => tool::shellcheck::parse(plain),
			Self::Statix => tool::statix::parse(plain),
			Self::Typos => tool::typos::parse(plain),
		}
	}

	#[must_use]
	pub fn pattern_error(pattern: &str) -> Option<String> {
		tool::pattern::error(pattern)
	}

	#[must_use]
	pub const fn tells_repair(&self) -> bool {
		matches!(self, Self::Cargo | Self::Ruff | Self::Statix | Self::Typos)
	}
}
