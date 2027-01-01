use crate::check_value::CheckValue;
use crate::preset::cargo_reach::{build_reach, example_reach, test_reach};
use crate::preset::clippy::clippy;
use crate::preset::dependency::dependency;
use crate::preset::flake_output::flake_output;
use crate::preset::follower;
use crate::preset::license_file::deny_reach;
use crate::preset::policy::policy;
use crate::preset::rustfmt::{reach as formatted_reach, rustfmt};
use crate::preset::tool_template::template;
use crate::preset::{Plain, Reach, Templated, cargo};

const CARGO: &str = "cargo";

#[derive(Clone, Copy, Debug)]
pub(super) enum PresetCode {
	Compile(Templated),
	Policy(Plain),
	Tool(Templated),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PresetKindName {
	Cargo,
	Output,
	Policy,
	Rustfmt,
	Test,
}

impl PresetCode {
	pub(super) const fn compiles(self) -> bool {
		matches!(self, Self::Compile(_))
	}

	pub(super) fn find(
		name: &str,
		kind: Option<PresetKindName>,
		value: &CheckValue,
	) -> Option<Self> {
		let program = value.command.as_ref().and_then(|argv| argv.first());
		Some(match kind {
			None => Self::Tool(template),
			Some(PresetKindName::Cargo) if program.is_none_or(|found| found != CARGO) => {
				Self::Tool(|tool, input| Ok(dependency(tool, input)))
			}
			Some(PresetKindName::Cargo) if name == "clippy" => Self::Compile(clippy),
			Some(PresetKindName::Cargo) => {
				Self::Compile(|tool, input| Ok(cargo::compiled(tool, input)))
			}
			Some(PresetKindName::Output) => Self::Tool(flake_output),
			Some(PresetKindName::Policy) => Self::Policy(policy(name)?),
			Some(PresetKindName::Rustfmt) => Self::Tool(rustfmt),
			Some(PresetKindName::Test) => Self::Compile(cargo::test),
		})
	}
}

impl PresetKindName {
	pub(super) const LIST: [(&'static str, Self); 5] = [
		("cargo", Self::Cargo),
		("output", Self::Output),
		("policy", Self::Policy),
		("rustfmt", Self::Rustfmt),
		("test", Self::Test),
	];
}

pub(super) fn reach(name: &str) -> Reach {
	match name {
		"advisory" | "deny" => |_, input| deny_reach(input),
		"clippy" | "rustdoc" => |_, input| build_reach(input),
		"coverage" | "test" => |_, input| test_reach(input),
		"doctest" => |_, input| example_reach(input),
		"rustfmt" => |_, input| formatted_reach(input),
		_ => follower::reach(name),
	}
}
