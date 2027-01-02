use crate::error_line::error_line;
use crate::tool::{self, Output};
use crate::{Parsed, ToolOutput, ToolText};

const NAME_LIST: &[&str] = &[
	"biome",
	"cargo",
	"cargo-deny",
	"cargo-machete",
	"cargo-outdated",
	"deadnix",
	"doctest",
	"gcc",
	"github",
	"gitleaks",
	"hadolint",
	"json",
	"path-list",
	"raw",
	"ruff",
	"rustfmt",
	"sarif",
	"shellcheck",
	"statix",
	"tap",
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
	Github,
	Gitleaks,
	#[default]
	Guess,
	Hadolint,
	Json,
	PathList,
	Pattern(String),
	Raw,
	Ruff,
	Rustfmt,
	Sarif,
	Shellcheck,
	Statix,
	Tap,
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
			"github" => Self::Github,
			"gitleaks" => Self::Gitleaks,
			"hadolint" => Self::Hadolint,
			"json" => Self::Json,
			"path-list" => Self::PathList,
			"raw" => Self::Raw,
			"ruff" => Self::Ruff,
			"rustfmt" => Self::Rustfmt,
			"sarif" => Self::Sarif,
			"shellcheck" => Self::Shellcheck,
			"statix" => Self::Statix,
			"tap" => Self::Tap,
			"typos" => Self::Typos,
			_ => return None,
		})
	}

	const fn keeps_text(&self) -> bool {
		matches!(
			self,
			Self::Gcc
				| Self::Github
				| Self::Guess
				| Self::Json
				| Self::PathList
				| Self::Pattern(_)
				| Self::Raw
				| Self::Tap
		)
	}

	#[must_use]
	pub const fn name_list() -> &'static [&'static str] {
		NAME_LIST
	}

	#[must_use]
	pub fn parse(&self, output: ToolOutput<'_>) -> Parsed {
		self.read(output.into())
	}

	#[must_use]
	pub fn pattern_error(pattern: &str) -> Option<String> {
		tool::pattern::error(pattern)
	}

	#[must_use]
	pub fn read(&self, text: ToolText) -> Parsed {
		let parsed = self.read_output(text.output());
		if self.keeps_text() {
			let error_line = error_line(text.output().stderr, None);
			return Parsed {
				error_line,
				text: text.into_text(),
				..parsed
			};
		}
		Parsed {
			error_line: error_line(text.output().stderr, Some(&parsed.text)),
			..parsed
		}
	}

	pub(crate) fn read_output(&self, output: Output<'_>) -> Parsed {
		match self {
			Self::Biome => tool::biome::parse(output),
			Self::Cargo => tool::cargo::parse(output),
			Self::CargoDeny => tool::cargo_deny::parse(output),
			Self::CargoMachete => tool::cargo_machete::parse(output),
			Self::CargoOutdated => tool::cargo_outdated::parse(output),
			Self::Deadnix => tool::deadnix::parse(output),
			Self::Doctest => tool::doctest::parse(output),
			Self::Gcc => tool::gcc::parse(output),
			Self::Github => tool::github::parse(output),
			Self::Gitleaks => tool::gitleaks::parse(output),
			Self::Guess | Self::Raw => Parsed::default(),
			Self::Hadolint => tool::hadolint::parse(output),
			Self::Json => tool::any_json::parse(output),
			Self::PathList => tool::path_list::parse(output),
			Self::Pattern(pattern) => tool::pattern::parse(pattern, output),
			Self::Ruff => tool::ruff::parse(output),
			Self::Rustfmt => tool::rustfmt::parse(output),
			Self::Sarif => tool::sarif::parse(output),
			Self::Shellcheck => tool::shellcheck::parse(output),
			Self::Statix => tool::statix::parse(output),
			Self::Tap => tool::tap::parse(output),
			Self::Typos => tool::typos::parse(output),
		}
	}

	#[must_use]
	pub const fn tells_repair(&self) -> bool {
		matches!(self, Self::Cargo | Self::Ruff | Self::Statix | Self::Typos)
	}
}
