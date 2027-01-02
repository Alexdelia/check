use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

use object::LinkedProgram;

use crate::atom_graph::AtomGraph;
use crate::c_library::is_of_toolchain;
use crate::link::file_name;
use crate::name_origin::NameOrigin;
use crate::pulled_input::{pulled_name_list, whole_unfound_library};
use crate::unknown_name::unknown_name;
use crate::{Link, LinkInput, Undecided};

pub(crate) fn no_unread_library<'program>(
	link: &Link,
	program: &'program LinkedProgram<'program>,
	graph: &AtomGraph<'_>,
	origin: &NameOrigin<'_>,
) -> Result<(), Undecided> {
	no_unread_needed(link, program)?;
	if !origin.is_open() {
		return Ok(());
	}
	if let Some(argument) = whole_unfound_library(link) {
		return Err(Undecided::UnknownFile(argument.display().to_string()));
	}
	if origin.unfound().is_some() && !program.has_name_table {
		return Err(origin.undecided(&[]));
	}
	unknown_name(program, graph, origin, &pulled_name_list(link))
		.map_or(Ok(()), |name| Err(origin.undecided(name)))
}

fn no_unread_needed(link: &Link, program: &LinkedProgram<'_>) -> Result<(), Undecided> {
	let is_read = |needed: &OsStr| {
		file_name(needed).is_some_and(|name| {
			link.library_name_set.contains(&name)
				|| link.input_list.iter().any(
					|input| matches!(input, LinkInput::Toolchain(path) if path.file_name() == Some(&name)),
				)
		})
	};
	program
		.needed_list
		.iter()
		.find(|name| !is_of_toolchain(name) && !is_read(OsStr::from_bytes(name)))
		.map_or(Ok(()), |name| {
			Err(Undecided::UnknownFile(
				String::from_utf8_lossy(name).into_owned(),
			))
		})
}
