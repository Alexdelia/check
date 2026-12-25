use policy::Policy;

use crate::Kind;
use crate::origin::Origin;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Subject {
	Command,
	Format,
	Message,
	Policy,
	PresetCommand,
	PresetFormat,
	Test,
}

impl Subject {
	pub(crate) fn advice(self, key: &str) -> Option<&'static str> {
		match (self, key) {
			(Self::Command, "argument") => Some("put the arguments in 'command'"),
			(Self::Format, "argument") => Some("put the arguments in 'format'"),
			(Self::Command | Self::Format, "config") => {
				Some("give the file as an argument, '{root}/<path>', and list it in 'input'")
			}
			(Self::Format | Self::PresetFormat, "fix") => {
				Some("remove it, a formatter repairs what it reports")
			}
			(
				Self::Format
				| Self::Message
				| Self::Policy
				| Self::PresetCommand
				| Self::PresetFormat
				| Self::Test,
				"batch",
			) => Some("remove it, only a 'command' of your own with 'file' takes 'batch'"),
			(
				Self::Command
				| Self::Format
				| Self::Message
				| Self::Policy
				| Self::PresetCommand
				| Self::PresetFormat
				| Self::Test,
				_,
			) => None,
		}
	}

	pub(crate) const fn label(self) -> &'static str {
		match self {
			Self::Command => "the command",
			Self::Format => "the formatter",
			Self::Message | Self::Policy => "the policy",
			Self::PresetCommand | Self::PresetFormat | Self::Test => "the preset",
		}
	}

	pub(crate) const fn of(origin: &Origin<'_>, kind: Option<&Kind>) -> Self {
		match *origin {
			Origin::Command(_) => Self::Command,
			Origin::Format(_) => Self::Format,
			Origin::Preset(_) => match kind {
				Some(&Kind::Format(_)) => Self::PresetFormat,
				Some(&Kind::Policy(Policy::CommitMessage(_))) => Self::Message,
				Some(&Kind::Policy(_)) => Self::Policy,
				Some(&Kind::Test(_)) => Self::Test,
				Some(&Kind::Command(_)) | None => Self::PresetCommand,
			},
		}
	}

	pub(crate) fn takes(self, key: &str) -> bool {
		let policy = matches!(self, Self::Message | Self::Policy);
		let command = matches!(self, Self::Command | Self::PresetCommand);
		let format = matches!(self, Self::Format | Self::PresetFormat);
		let own = matches!(self, Self::Command | Self::Format);
		match key {
			"argument" | "config" => !policy && !own,
			"batch" | "command" => self == Self::Command,
			"directory" | "env" | "input" | "network" | "pass_env" => !policy,
			"exclude" | "file" => self != Self::Message,
			"finding_exit" | "fix" | "parser" | "pass_exit" | "variant" | "warning_fails" => {
				command
			}
			"format" => self == Self::Format,
			"marker" => command || self == Self::Test,
			"preset" => !own,
			"program" => command || format || self == Self::Test,
			_ => true,
		}
	}
}
