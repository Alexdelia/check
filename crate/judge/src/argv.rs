use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use setting::{FILE_PLACEHOLDER, ROOT_PLACEHOLDER, VARIANT_PLACEHOLDER};

use crate::file_argument::file_argument;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Word {
	File(OsString),
	Plain(OsString),
}

impl Word {
	pub(crate) fn text(&self) -> &OsStr {
		match self {
			Self::File(text) | Self::Plain(text) => text,
		}
	}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ArgvPlace<'place> {
	pub directory: &'place Path,
	pub root: &'place Path,
}

impl ArgvPlace<'_> {
	pub(crate) fn word_list(self, argv: &[String], file_list: Option<&[PathBuf]>) -> Vec<Word> {
		let Some(given_list) = file_list else {
			return argv
				.iter()
				.map(|argument| Word::Plain(filled(argument, self.root, None)))
				.collect();
		};
		let argument_list: Vec<OsString> = given_list
			.iter()
			.map(|file| file_argument(self.directory, file))
			.collect();
		let first = argument_list.first().map(OsString::as_os_str);
		let mut word_list = Vec::new();
		for (position, argument) in argv.iter().enumerate() {
			if argument != FILE_PLACEHOLDER {
				word_list.push(Word::Plain(filled(argument, self.root, first)));
			} else if position == 0 {
				word_list.extend(
					given_list
						.iter()
						.map(|file| Word::File(self.root.join(file).into_os_string())),
				);
			} else {
				word_list.extend(argument_list.iter().cloned().map(Word::File));
			}
		}
		if !argv
			.iter()
			.any(|argument| argument.contains(FILE_PLACEHOLDER))
		{
			word_list.extend(argument_list.into_iter().map(Word::File));
		}
		word_list
	}
}

pub(crate) fn takes_one_file(argv: &[String]) -> bool {
	argv.iter().enumerate().any(|(position, argument)| {
		argument.contains(FILE_PLACEHOLDER) && (position == 0 || argument != FILE_PLACEHOLDER)
	})
}

pub(crate) fn variant_argv_list(argv: &[String], variant_list: &[Vec<String>]) -> Vec<Vec<String>> {
	let has_place = argv.iter().any(|argument| argument == VARIANT_PLACEHOLDER);
	if variant_list.is_empty() || !has_place {
		return vec![with_variant(argv, &[])];
	}
	variant_list
		.iter()
		.map(|variant| with_variant(argv, variant))
		.collect()
}

fn filled(argument: &str, root: &Path, file: Option<&OsStr>) -> OsString {
	let mut text = OsString::new();
	let mut rest = argument;
	while let Some((before, value, after)) = next_place(rest, root, file) {
		text.push(before);
		text.push(value);
		rest = after;
	}
	text.push(rest);
	text
}

fn next_place<'text>(
	text: &'text str,
	root: &'text Path,
	file: Option<&'text OsStr>,
) -> Option<(&'text str, &'text OsStr, &'text str)> {
	[
		(ROOT_PLACEHOLDER, Some(root.as_os_str())),
		(FILE_PLACEHOLDER, file),
	]
	.into_iter()
	.filter_map(|(placeholder, value)| {
		let (before, after) = text.split_once(placeholder)?;
		Some((before, value?, after))
	})
	.min_by_key(|(before, _, _)| before.len())
}

fn with_variant(argv: &[String], variant: &[String]) -> Vec<String> {
	argv.iter()
		.flat_map(|argument| {
			if argument == VARIANT_PLACEHOLDER {
				variant.to_vec()
			} else {
				vec![argument.clone()]
			}
		})
		.collect()
}
