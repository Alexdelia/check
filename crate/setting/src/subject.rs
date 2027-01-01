use crate::origin::Origin;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Subject {
	Command,
	Format,
	Message,
	Policy,
	PresetCommand,
	PresetFolder,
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
				| Self::PresetFolder
				| Self::PresetFormat
				| Self::Test,
				"batch",
			) => Some("remove it, only a 'command' of your own with 'file' takes 'batch'"),
			(Self::Test, "marker") => {
				Some("write 1 check per folder, each with 'preset' and 'directory'")
			}
			(
				Self::Command
				| Self::Format
				| Self::Message
				| Self::Policy
				| Self::PresetCommand
				| Self::PresetFolder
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
			Self::PresetCommand | Self::PresetFolder | Self::PresetFormat | Self::Test => {
				"the preset"
			}
		}
	}

	pub(crate) const fn of(origin: &Origin<'_>) -> Self {
		match *origin {
			Origin::Command(_) => Self::Command,
			Origin::Format(_) => Self::Format,
			Origin::Preset(preset) => preset.subject,
		}
	}
}
