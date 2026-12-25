use std::ops::BitOr;

use crate::argument::{is_closing, is_opening, is_plain_path_inside};
use crate::token::Token;

const ALIAS: &str = "as";
const HARMLESS_LIST: [&str; 13] = [
	"DirBuilder",
	"DirEntry",
	"FileType",
	"Metadata",
	"Permissions",
	"ReadDir",
	"create_dir",
	"create_dir_all",
	"remove_dir",
	"remove_dir_all",
	"remove_file",
	"set_permissions",
	"write",
];
const IMPORT: &str = "use";
const MODULE: &str = "fs";
const OPAQUE_LIST: [&str; 2] = ["Command", "OpenOptions"];
const READ_LIST: [&str; 10] = [
	"canonicalize",
	"exists",
	"is_dir",
	"is_file",
	"is_symlink",
	"metadata",
	"read_link",
	"read_to_string",
	"symlink_metadata",
	"try_exists",
];
const WALK_LIST: [&str; 9] = [
	"Walk",
	"WalkBuilder",
	"WalkDir",
	"glob",
	"glob_with",
	"globwalk",
	"jwalk",
	"read_dir",
	"walkdir",
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FileAccess {
	pub is_opaque: bool,
	pub is_plain: bool,
	pub walk: Walk,
}

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum Walk {
	#[default]
	Absent,
	Known,
	Unknown,
}

impl FileAccess {
	#[must_use]
	pub fn any(self) -> bool {
		self.is_opaque || self.is_plain || self.walk != Walk::Absent
	}

	const fn read(is_plain: bool) -> Self {
		Self {
			is_opaque: !is_plain,
			is_plain,
			walk: Walk::Absent,
		}
	}

	const fn walked(is_plain: bool) -> Self {
		Self {
			is_opaque: !is_plain,
			is_plain,
			walk: if is_plain { Walk::Known } else { Walk::Unknown },
		}
	}
}

impl BitOr for FileAccess {
	type Output = Self;

	fn bitor(self, rhs: Self) -> Self {
		Self {
			is_opaque: self.is_opaque || rhs.is_opaque,
			is_plain: self.is_plain || rhs.is_plain,
			walk: self.walk.max(rhs.walk),
		}
	}
}

pub(crate) fn file_access(token_list: &[Token]) -> FileAccess {
	let mut found = FileAccess::default();
	let mut rest = token_list;
	while let Some((token, after)) = rest.split_first() {
		if token.is_word(IMPORT) && !after.first().is_some_and(|next| next.is_sign('<')) {
			let end = after
				.iter()
				.position(|next| next.is_sign(';'))
				.unwrap_or(after.len());
			let (import, following) = after.split_at_checked(end).unwrap_or((after, &[]));
			found = found | imported(import);
			rest = following;
			continue;
		}
		if let Some(word) = token.word() {
			found = found | named(word, after);
		}
		rest = after;
	}
	found
}

fn argument_after(rest: &[Token]) -> Option<&[Token]> {
	match rest {
		[opening, argument @ ..] if is_opening(opening) => Some(argument),
		[call, opening, argument @ ..] if call.is_sign('!') && is_opening(opening) => {
			Some(argument)
		}
		_ => None,
	}
}

fn imported(import: &[Token]) -> FileAccess {
	let holds = |list: &[&str]| {
		import
			.iter()
			.filter_map(Token::word)
			.any(|word| list.contains(&word))
	};
	let is_renamed = holds(&[ALIAS]);
	let hides_module = holds(&[MODULE])
		&& (holds(&["copy", "read"]) || import.iter().any(|token| token.is_sign('*')));
	let hides_name = is_renamed && holds(&["File", "Command", "OpenOptions", MODULE]);
	let hides_read = is_renamed && holds(&READ_LIST);
	if is_renamed && holds(&WALK_LIST) {
		return FileAccess::walked(false);
	}
	if hides_module || hides_name || hides_read {
		return FileAccess::read(false);
	}
	FileAccess::default()
}

fn is_plain_call(rest: &[Token]) -> bool {
	argument_after(rest).is_some_and(|argument| {
		!argument.first().is_some_and(is_closing) && is_plain_path_inside(argument)
	})
}

fn method(rest: &[Token]) -> Option<(&str, &[Token])> {
	match rest {
		[first, second, Token::Word(name), after @ ..]
			if first.is_sign(':') && second.is_sign(':') =>
		{
			Some((name, after))
		}
		_ => None,
	}
}

fn named(word: &str, rest: &[Token]) -> FileAccess {
	if WALK_LIST.contains(&word) {
		return match method(rest) {
			Some(("new", after)) => FileAccess::walked(is_plain_call(after)),
			Some((name, _)) if WALK_LIST.contains(&name) => FileAccess::default(),
			_ => FileAccess::walked(is_plain_call(rest)),
		};
	}
	if OPAQUE_LIST.contains(&word) {
		return FileAccess::read(false);
	}
	if READ_LIST.contains(&word) {
		return FileAccess::read(is_plain_call(rest));
	}
	match (word, method(rest)) {
		("File", Some(("open" | "open_buffered", after))) => FileAccess::read(is_plain_call(after)),
		("File", Some(("options", _))) => FileAccess::read(false),
		(MODULE, Some((name, after)))
			if name != "File"
				&& !HARMLESS_LIST.contains(&name)
				&& !READ_LIST.contains(&name)
				&& !WALK_LIST.contains(&name) =>
		{
			FileAccess::read(is_plain_call(after))
		}
		_ => FileAccess::default(),
	}
}
