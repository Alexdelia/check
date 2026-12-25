use std::ops::BitOr as _;

use super::language::Language;
use crate::byte_search::byte_position;

pub(super) fn may_hold_comment(content: &[u8], language: Language) -> bool {
	match language {
		Language::Bash | Language::Toml | Language::Yaml => holds_hash(content),
		Language::Nix => holds_hash(content) || holds_slash_opening(content),
		Language::Python => true,
		Language::Rust | Language::TypeScript | Language::TypeScriptMarkup => {
			holds_slash_opening(content)
		}
	}
}

fn holds_hash(content: &[u8]) -> bool {
	byte_position(content, b'#').is_some()
}

fn holds_slash_opening(content: &[u8]) -> bool {
	content
		.iter()
		.zip(content.iter().skip(1))
		.map(|(byte, next)| {
			u8::from(*byte == b'/') & (u8::from(*next == b'/') | u8::from(*next == b'*'))
		})
		.fold(0, u8::bitor)
		!= 0
}
