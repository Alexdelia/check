use std::ffi::OsStr;
use std::path::Path;

use crate::argument::{is_closing, package_folder_end};
use crate::file_access::{Walk, file_access};
use crate::token::Token;

const ANCHOR_LIST: [&str; 5] = [
	"CARGO_MANIFEST_DIR",
	"CARGO_MANIFEST_PATH",
	"CARGO_TARGET_TMPDIR",
	"OUT_DIR",
	"current_dir",
];
const BINARY_VARIABLE: &str = "CARGO_BIN_EXE";
const CLIMB: &str = "..";
const CUT_LIST: [&str; 24] = [
	"as_bytes",
	"bytes",
	"char_indices",
	"chars",
	"components",
	"file_prefix",
	"find",
	"get",
	"replace",
	"replacen",
	"rfind",
	"rsplit",
	"rsplit_once",
	"rsplitn",
	"set_file_name",
	"split",
	"split_at",
	"split_once",
	"splitn",
	"strip_suffix",
	"take",
	"trim_end_matches",
	"truncate",
	"with_file_name",
];
const DISCOVERY_LIST: [&str; 10] = [
	"MetadataCommand",
	"cargo_metadata",
	"crate_root",
	"current_exe",
	"discover",
	"git2",
	"gix",
	"locate-project",
	"project_root",
	"toplevel",
];
const PARENT_PART_LIST: [&str; 5] = [
	"ancestor",
	"parent",
	"workspace_dir",
	"workspace_folder",
	"workspace_root",
];
const PATHSPEC_LIST: [&str; 2] = [":(", ":/"];
const PROGRAM_LIST: [&str; 24] = [
	"CARGO", "awk", "bazel", "bun", "bunx", "deno", "env", "go", "hg", "jj", "just", "make", "nix",
	"node", "npm", "npx", "nu", "perl", "pnpm", "python", "python3", "ruby", "uv", "yarn",
];
const SHELL_LIST: [&str; 11] = [
	"bash", "busybox", "cargo", "cmd", "dash", "fish", "git", "ksh", "pwsh", "sh", "zsh",
];
const STEP_LIST: [&str; 2] = ["metadata", "pop"];
const URL_LIST: [&str; 2] = ["http://", "https://"];

pub(crate) fn leaves(token_list: &[Token]) -> bool {
	file_access(token_list).walk == Walk::Unknown
		|| cuts_a_known_folder(token_list)
		|| joins_a_climb(token_list)
		|| (0..token_list.len())
			.filter_map(|at| Some((at, token_list.get(at..)?)))
			.any(|(at, rest)| match rest.first() {
				Some(Token::Literal(text)) => is_literal_outside(text, token_list, at),
				Some(Token::Word(word)) => is_step_outside(word),
				Some(Token::Documentation(_) | Token::Sign(_)) | None => false,
			})
}

fn cuts_a_known_folder(token_list: &[Token]) -> bool {
	let holds = |is_wanted: &dyn Fn(&str) -> bool| {
		token_list.iter().any(|token| match token {
			Token::Literal(text) | Token::Word(text) => is_wanted(text),
			Token::Documentation(_) | Token::Sign(_) => false,
		})
	};
	let names_own_file = token_list
		.windows(2)
		.any(|window| matches!(window, [name, call] if name.is_word("file") && call.is_sign('!')));
	let is_anchor = |text: &str| ANCHOR_LIST.contains(&text) || text.contains(BINARY_VARIABLE);
	(names_own_file || holds(&is_anchor))
		&& (holds(&|text| CUT_LIST.contains(&text)) || slices(token_list))
}

fn is_after_package_folder(token_list: &[Token], at: usize) -> bool {
	const LONGEST_ANCHOR: usize = 6;
	at.checked_sub(LONGEST_ANCHOR)
		.and_then(|start| token_list.get(start..at))
		.and_then(package_folder_end)
		.is_some_and(|rest| matches!(rest, [comma] if comma.is_sign(',')))
}

fn is_literal_outside(text: &str, token_list: &[Token], at: usize) -> bool {
	if text.contains(CLIMB) || names_program(text) {
		return true;
	}
	if text.starts_with('/') && !is_after_package_folder(token_list, at) {
		return true;
	}
	let without_url = URL_LIST
		.iter()
		.fold(text.to_owned(), |known, url| known.replace(url, ""));
	PATHSPEC_LIST.iter().any(|spec| without_url.contains(spec)) || is_discovery(text)
}

fn is_discovery(text: &str) -> bool {
	text.contains("workspace_root")
		|| text.contains("show-toplevel")
		|| text
			.split(|letter: char| !letter.is_alphanumeric() && letter != '_' && letter != '-')
			.any(|word| DISCOVERY_LIST.contains(&word) || word == "metadata")
}

fn is_step_outside(word: &str) -> bool {
	let small = word.to_lowercase();
	STEP_LIST.contains(&word)
		|| DISCOVERY_LIST.contains(&word)
		|| PARENT_PART_LIST.iter().any(|part| small.contains(part))
}

fn joins_a_climb(token_list: &[Token]) -> bool {
	let mut before = "";
	let mut is_joined = false;
	for token in token_list {
		match token {
			Token::Literal(text) => {
				if is_joined && before.ends_with('.') && text.starts_with('.') {
					return true;
				}
				before = text;
				is_joined = true;
			}
			Token::Word(word) if word == "repeat" && before.ends_with('.') => return true,
			Token::Sign(',' | '.' | '+' | '&') | Token::Documentation(_) => {}
			Token::Sign(_) | Token::Word(_) => is_joined = is_closing(token) && is_joined,
		}
	}
	false
}

fn names_program(text: &str) -> bool {
	let is_named = |word: &str, list: &[&str]| {
		Path::new(word)
			.file_name()
			.and_then(OsStr::to_str)
			.is_some_and(|name| list.contains(&name))
	};
	is_named(text, &PROGRAM_LIST)
		|| text
			.split_whitespace()
			.next()
			.is_some_and(|word| is_named(word, &SHELL_LIST))
}

fn slices(token_list: &[Token]) -> bool {
	token_list.windows(3).any(|window| match window {
		[opening, first, second] => {
			opening.is_sign('[') && first.is_sign('.') && second.is_sign('.')
		}
		_ => false,
	})
}
