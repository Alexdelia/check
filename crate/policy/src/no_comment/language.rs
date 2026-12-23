use std::path::Path;

use super::candidate::may_hold_comment;
use super::comment::Comment;
use super::{bash, nix, python, rust, toml, typescript, yaml};
use crate::file_name::has_suffix;

const SUFFIX_LIST: [(&str, Language); 10] = [
	(".rs", Language::Rust),
	(".ts", Language::TypeScript),
	(".tsx", Language::TypeScriptMarkup),
	(".nix", Language::Nix),
	(".sh", Language::Bash),
	(".bash", Language::Bash),
	(".toml", Language::Toml),
	(".yml", Language::Yaml),
	(".yaml", Language::Yaml),
	(".py", Language::Python),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Language {
	Bash,
	Nix,
	Python,
	Rust,
	Toml,
	TypeScript,
	TypeScriptMarkup,
	Yaml,
}

impl Language {
	pub(super) fn comment_list(self, content: &[u8]) -> Vec<Comment> {
		if !may_hold_comment(content, self) {
			return Vec::new();
		}
		match self {
			Self::Bash => bash::comment_list(content),
			Self::Nix => nix::comment_list(content),
			Self::Python => python::comment_list(content),
			Self::Rust => rust::comment_list(content),
			Self::Toml => toml::comment_list(content),
			Self::TypeScript => typescript::comment_list(content, false),
			Self::TypeScriptMarkup => typescript::comment_list(content, true),
			Self::Yaml => yaml::comment_list(content),
		}
	}

	pub(super) fn of(path: &Path) -> Option<Self> {
		SUFFIX_LIST
			.iter()
			.find(|entry| has_suffix(path, entry.0))
			.map(|entry| entry.1)
	}
}
