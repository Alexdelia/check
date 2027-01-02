use crate::ValueKind;

impl ValueKind {
	pub(crate) const fn bad(self) -> &'static str {
		match self {
			Self::Boolean | Self::NixSource | Self::Regex => "1",
			Self::Branch | Self::StringList => "\"--all\"",
			Self::ByteSize => "\"many\"",
			Self::Cache => "24",
			Self::CheckMap | Self::Section => "true",
			Self::Choice(_) => "\"no such word\"",
			Self::Command => "[\"\"]",
			Self::Count => "0",
			Self::Duration => "\"10 minutes\"",
			Self::EnvironmentMap => "{ PATH = \"/bin\" }",
			Self::Exclusion | Self::PatternList => "[\"!a\"]",
			Self::ExitList => "[256]",
			Self::FileList | Self::FilledTextList | Self::ReplacementList | Self::VariantList => {
				"[]"
			}
			Self::FilledText => "\"\"",
			Self::Input => "\"traced\"",
			Self::Marker => "\"*.json\"",
			Self::NameList => "[\"a\", \"a\"]",
			Self::OutsidePath | Self::Path => "\"../a\"",
			Self::OutsidePathList => "[\"../a\"]",
			Self::Parser => "\"no such parser\"",
			Self::Percentage => "101",
			Self::PresetList => "[\"typos\", \"typos\"]",
			Self::Stage => "\"pre-commit\"",
			Self::Text => "\" \"",
			Self::VariableList => "[\"A=1\"]",
			Self::Version => "\"1.x\"",
		}
	}

	pub(crate) fn good(self) -> String {
		let fixed = match self {
			Self::Choice(name_list) => {
				return toml::Value::from(name_list.first().copied().unwrap_or_default())
					.to_string();
			}
			Self::Boolean | Self::NixSource => "true",
			Self::Branch => "\"origin/main\"",
			Self::ByteSize => "\"1 MiB\"",
			Self::Cache | Self::Duration => "\"24h\"",
			Self::CheckMap | Self::Section => "{}",
			Self::Command => "[\"a\", \"--b\"]",
			Self::Count => "3",
			Self::EnvironmentMap => "{ A = \"1\" }",
			Self::Exclusion | Self::FileList => "[\"a/\", \"!a/b\", { regex = '^c' }]",
			Self::ExitList => "[1, 2]",
			Self::FilledText | Self::Marker | Self::Path | Self::Regex | Self::Text => "\"a\"",
			Self::FilledTextList | Self::NameList | Self::StringList => "[\"a\", \"b\"]",
			Self::Input => "[\"a\", \"!b\"]",
			Self::OutsidePath => "\"dx/lint.toml\"",
			Self::OutsidePathList => "[\"dx/lint.toml\"]",
			Self::Parser => "{ pattern = '(?P<message>.+)' }",
			Self::PatternList => "[\"*.nix\"]",
			Self::Percentage => "99.5",
			Self::PresetList => "[\"typos\"]",
			Self::ReplacementList => "[{ id = [\"a\"], source = [\"b/c\"] }]",
			Self::Stage => "\"push\"",
			Self::VariableList => "[\"A\", \"B_*\"]",
			Self::VariantList => "[[], [\"--a\"]]",
			Self::Version => "\"0.1.0\"",
		};
		fixed.to_owned()
	}
}
