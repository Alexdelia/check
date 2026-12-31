use std::ffi::OsString;
use std::path::Path;

use capture::Call;

pub(crate) const SUBCOMMAND: &str = "launcher";

const HERE: &str = ".";
const ON_TERMINAL: &str = "terminal";
const WITHOUT_TERMINAL: &str = "session";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Order<'word> {
	pub folder: Option<&'word Path>,
	pub takes_terminal: bool,
	pub unit: u64,
}

impl<'word> Order<'word> {
	pub(crate) fn read(argument_list: &'word [OsString]) -> Option<(Self, Call)> {
		let [_, subcommand, folder, unit, session, program, rest @ ..] = argument_list else {
			return None;
		};
		let takes_terminal = session == ON_TERMINAL;
		if subcommand != SUBCOMMAND || !(takes_terminal || session == WITHOUT_TERMINAL) {
			return None;
		}
		let order = Self {
			folder: Some(Path::new(folder)).filter(|path| !path.as_os_str().is_empty()),
			takes_terminal,
			unit: unit.to_str()?.parse().ok()?,
		};
		Some((order, Call::new(program, HERE).argument_list(rest)))
	}

	#[must_use]
	pub fn word_list(&self) -> Vec<OsString> {
		let session = if self.takes_terminal {
			ON_TERMINAL
		} else {
			WITHOUT_TERMINAL
		};
		vec![
			OsString::from(SUBCOMMAND),
			self.folder.map_or_else(OsString::new, OsString::from),
			OsString::from(self.unit.to_string()),
			OsString::from(session),
		]
	}
}
