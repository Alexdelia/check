use std::collections::BTreeSet;
use std::ffi::OsStr;

use object::{LinkedProgram, PlacedName, is_mangled};

use crate::c_library::has_shared_c_library;
use crate::compiler_name::is_of_compiler;
use crate::held_name::HeldName;
use crate::known_content::KnownContent;
use crate::linker_name::is_made_by_linker;
use crate::start_name::{is_of_start_file, is_start_function_of_start_file};
use crate::unfound_library::unfound_library;
use crate::{Link, Undecided};

pub(crate) struct NameOrigin<'program> {
	has_shared_c_library: bool,
	held: &'program HeldName<'program>,
	known: KnownContent<'program>,
	program: &'program LinkedProgram<'program>,
	shared_set: BTreeSet<&'program [u8]>,
	unfound: Option<&'program OsStr>,
}

impl<'program> NameOrigin<'program> {
	pub(crate) const fn counts_every_name(&self) -> bool {
		self.unfound.is_some() && self.has_shared_c_library
	}

	fn is_of_compiler(&self, place: &PlacedName<'_>) -> bool {
		let is_shown = !place.is_local && !place.is_hidden;
		self.unfound.is_none() && is_of_compiler(place.name, is_shown)
	}

	pub(crate) const fn is_open(&self) -> bool {
		self.unfound.is_some() || self.has_shared_c_library
	}

	pub(crate) fn is_shared(&self, name: &[u8]) -> bool {
		self.shared_set.contains(name)
	}

	fn is_told(&self, place: &PlacedName<'_>) -> bool {
		is_mangled(place.name)
			|| is_of_start_file(place.name)
			|| is_made_by_linker(self.program, place)
			|| self.is_of_compiler(place)
			|| self.known.holds(self.held, place)
	}

	pub(crate) fn is_unknown(&self, place_list: &[&PlacedName<'_>]) -> bool {
		let mut shared_list = place_list.iter().filter(|place| !place.is_local).peekable();
		if shared_list.peek().is_none() {
			!place_list.iter().any(|place| self.is_told(place))
		} else {
			!shared_list.all(|place| self.is_told(place))
		}
	}

	pub(crate) fn is_unknown_start(&self, place_list: &[&PlacedName<'_>]) -> bool {
		self.is_open()
			&& !place_list.iter().any(|place| {
				is_mangled(place.name)
					|| is_start_function_of_start_file(place.name)
					|| self.is_of_compiler(place)
					|| self.known.starts(self.held, place)
			})
	}

	pub(crate) fn new(
		link: &'program Link,
		program: &'program LinkedProgram<'program>,
		held: &'program HeldName<'program>,
	) -> Self {
		Self {
			has_shared_c_library: has_shared_c_library(program),
			held,
			known: KnownContent::new(link),
			program,
			shared_set: shared_set(program),
			unfound: unfound_library(link),
		}
	}

	pub(crate) fn undecided(&self, name: &[u8]) -> Undecided {
		self.unfound.map_or_else(
			|| Undecided::UnknownFunction(String::from_utf8_lossy(name).into_owned()),
			|library| Undecided::UnknownFile(format!("-l{name}", name = library.display())),
		)
	}

	pub(crate) const fn unfound(&self) -> Option<&'program OsStr> {
		self.unfound
	}
}

fn shared_set<'program>(program: &LinkedProgram<'program>) -> BTreeSet<&'program [u8]> {
	let adopted_set: BTreeSet<&[u8]> = program.adopted_list.iter().copied().collect();
	let address_set: BTreeSet<u64> = program
		.name_list
		.iter()
		.filter(|place| adopted_set.contains(place.name))
		.map(|place| place.address)
		.collect();
	program
		.name_list
		.iter()
		.filter(|place| address_set.contains(&place.address))
		.map(|place| place.name)
		.chain(program.imported_set.iter().copied())
		.chain(adopted_set.iter().copied())
		.collect()
}
