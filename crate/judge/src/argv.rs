use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use setting::{FILE_PLACEHOLDER, ROOT_PLACEHOLDER, VARIANT_PLACEHOLDER};

use crate::file_argument::file_argument;

const ABSOLUTE_PLACEHOLDER: &str = "{root}/{file}";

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

struct Filling {
	value_list: Vec<(&'static str, OsString)>,
}

impl ArgvPlace<'_> {
	pub(crate) fn word_list(self, argv: &[String], file_list: Option<&[PathBuf]>) -> Vec<Word> {
		let Some(given_list) = file_list else {
			let filling = Filling::new(self, None);
			return argv
				.iter()
				.map(|argument| Word::Plain(filling.filled(argument)))
				.collect();
		};
		let filling = Filling::new(self, given_list.first().map(PathBuf::as_path));
		let argument_list: Vec<OsString> = given_list
			.iter()
			.map(|file| file_argument(self.directory, file))
			.collect();
		let mut word_list = Vec::new();
		for (position, argument) in argv.iter().enumerate() {
			if argument != FILE_PLACEHOLDER {
				word_list.push(Word::Plain(filling.filled(argument)));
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

impl Filling {
	fn filled(&self, argument: &str) -> OsString {
		let mut text = OsString::new();
		let mut rest = argument;
		while let Some((before, value, after)) = self.next(rest) {
			text.push(before);
			text.push(value);
			rest = after;
		}
		text.push(rest);
		text
	}

	fn new(place: ArgvPlace<'_>, file: Option<&Path>) -> Self {
		let absolute =
			file.map(|path| (ABSOLUTE_PLACEHOLDER, place.root.join(path).into_os_string()));
		let relative = file.map(|path| (FILE_PLACEHOLDER, file_argument(place.directory, path)));
		Self {
			value_list: absolute
				.into_iter()
				.chain(relative)
				.chain([(ROOT_PLACEHOLDER, place.root.as_os_str().to_owned())])
				.collect(),
		}
	}

	fn next<'text>(&self, text: &'text str) -> Option<(&'text str, &OsStr, &'text str)> {
		self.value_list
			.iter()
			.filter_map(|(placeholder, value)| {
				let (before, after) = text.split_once(placeholder)?;
				Some((before, value.as_os_str(), after))
			})
			.min_by_key(|(before, _, _)| before.len())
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
