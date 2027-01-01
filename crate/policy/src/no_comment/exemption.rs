use super::comment::{Comment, CommentKind};
use super::cursor::{Cursor, is_blank};
use super::language::Language;
use super::slash::{BLOCK_CLOSING, BLOCK_OPENING, LINE_OPENING};

const HASH: &[u8] = b"#";
const MARKER_LIST: [&[u8]; 2] = [b"TODO:", b"FIXME:"];
const SCHEMA_LINE: &[u8] = b"#:schema ";
const SCHEME_LIST: [&str; 2] = ["http://", "https://"];
const SHEBANG: &[u8] = b"#!/";

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Verdict {
	Exempt,
	Refused,
	SecondComment { offset: usize },
}

pub(super) fn verdict(content: &[u8], comment: Comment, language: Language) -> Verdict {
	let text = content.get(comment.start..comment.end).unwrap_or_default();
	if comment.start == 0 && text.starts_with(SHEBANG) {
		return Verdict::Exempt;
	}
	let before = content.get(..comment.start).unwrap_or_default();
	if language == Language::Toml && is_alone(before) && text.starts_with(SCHEMA_LINE) {
		return Verdict::Exempt;
	}
	if comment.kind == CommentKind::Line && is_alone(before) && is_bare_link(text) {
		return Verdict::Exempt;
	}
	let Some(note) = marker_note(text, comment.kind, language) else {
		return Verdict::Refused;
	};
	second_opening(note, language).map_or(Verdict::Exempt, |index| Verdict::SecondComment {
		offset: comment
			.start
			.saturating_add(text.len().saturating_sub(note.len()))
			.saturating_add(index),
	})
}

fn is_alone(before: &[u8]) -> bool {
	before
		.iter()
		.rev()
		.take_while(|byte| **byte != b'\n')
		.all(u8::is_ascii_whitespace)
}

fn is_bare_link(text: &[u8]) -> bool {
	let opened = text
		.strip_prefix(LINE_OPENING)
		.map(without_document_mark)
		.or_else(|| text.strip_prefix(HASH))
		.unwrap_or_default();
	let lossy = String::from_utf8_lossy(opened);
	let trimmed = lossy.trim();
	let link = trimmed.strip_prefix('<').unwrap_or(trimmed);
	SCHEME_LIST.iter().any(|scheme| {
		link.strip_prefix(scheme)
			.is_some_and(|address| !address.is_empty() && !address.contains(char::is_whitespace))
	})
}

fn without_document_mark(text: &[u8]) -> &[u8] {
	text.strip_prefix(b"/")
		.or_else(|| text.strip_prefix(b"!"))
		.unwrap_or(text)
}

fn marker_note(text: &[u8], kind: CommentKind, language: Language) -> Option<&[u8]> {
	let opened = match kind {
		CommentKind::Block => text.strip_prefix(BLOCK_OPENING)?,
		CommentKind::Docstring | CommentKind::Line => text
			.strip_prefix(HASH)
			.or_else(|| slash_text(text, language))?,
	};
	let mut cursor = Cursor::new(opened);
	cursor.skip_while(is_blank);
	MARKER_LIST
		.iter()
		.find_map(|marker| cursor.rest().strip_prefix(*marker))
}

fn slash_text(text: &[u8], language: Language) -> Option<&[u8]> {
	let opened = text.strip_prefix(LINE_OPENING)?;
	Some(if language == Language::Rust {
		without_document_mark(opened)
	} else {
		opened
	})
}

fn second_opening(note: &[u8], language: Language) -> Option<usize> {
	let inner = note.strip_suffix(BLOCK_CLOSING).unwrap_or(note);
	match language {
		Language::Rust | Language::TypeScript | Language::TypeScriptMarkup => {
			spaced_opening(inner, &[LINE_OPENING, BLOCK_OPENING])
		}
		Language::Nix => [hash_opening(inner), spaced_opening(inner, &[BLOCK_OPENING])]
			.into_iter()
			.flatten()
			.min(),
		Language::Bash | Language::Python | Language::Toml | Language::Yaml => hash_opening(inner),
	}
}

fn spaced_opening(note: &[u8], opening_list: &[&[u8]]) -> Option<usize> {
	(1..note.len()).find(|index| {
		let spaced = note
			.get(index.saturating_sub(1))
			.is_some_and(u8::is_ascii_whitespace);
		let rest = note.get(*index..).unwrap_or_default();
		spaced && opening_list.iter().any(|opening| rest.starts_with(opening))
	})
}

fn hash_opening(note: &[u8]) -> Option<usize> {
	(0..note.len()).find(|index| {
		note.get(*index) == Some(&b'#')
			&& !note
				.get(index.saturating_add(1))
				.is_some_and(u8::is_ascii_digit)
	})
}
