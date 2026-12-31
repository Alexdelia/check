use std::ffi::OsString;
use std::iter;

use proc::OwnLauncher;

pub const LAUNCHER: OwnLauncher = OwnLauncher::new(&[SUBCOMMAND]);

const END_OF_OPTION_LIST: &str = "--";
const SUBCOMMAND: &str = "launcher";
const WORD: &str = "--word";

#[must_use]
pub fn launcher_argument_list(word_list: &[OsString]) -> Vec<OsString> {
	iter::once(OsString::from(SUBCOMMAND))
		.chain(
			word_list
				.iter()
				.flat_map(|word| [OsString::from(WORD), word.clone()]),
		)
		.chain([OsString::from(END_OF_OPTION_LIST)])
		.collect()
}
