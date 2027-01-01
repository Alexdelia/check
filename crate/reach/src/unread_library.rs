use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

use object::LinkedProgram;

use crate::atom_graph::AtomGraph;
use crate::c_library::{has_shared_c_library, is_of_toolchain};
use crate::link::file_name;
use crate::pulled_input::{pulled_name_list, whole_unfound_library};
use crate::unknown_name::unknown_name;
use crate::{Link, LinkInput, Undecided};

const C_LIBRARY_LIST: [&[u8]; 12] = [
	b"atomic", b"c", b"dl", b"gcc", b"gcc_eh", b"gcc_s", b"m", b"pthread", b"rt", b"stdc++",
	b"unwind", b"util",
];

pub(crate) fn no_unread_library(
	link: &Link,
	program: &LinkedProgram<'_>,
	graph: &AtomGraph<'_>,
) -> Result<(), Undecided> {
	no_unread_needed(link, program)?;
	let unfound = link.unfound_list.iter().find(|name| !is_of_c_library(name));
	if unfound.is_none() && !has_shared_c_library(program) {
		return Ok(());
	}
	if let Some(argument) = whole_unfound_library(link) {
		return Err(Undecided::UnknownFile(argument.display().to_string()));
	}
	let unknown = unknown_name(program, graph, &pulled_name_list(link));
	match (unfound, unknown) {
		(Some(name), Some(_)) => Err(unread(name)),
		(Some(name), None) if !program.has_name_table => Err(unread(name)),
		(None, Some(name)) => Err(Undecided::UnknownFunction(
			String::from_utf8_lossy(name).into_owned(),
		)),
		(_, None) => Ok(()),
	}
}

fn is_of_c_library(name: &OsString) -> bool {
	let text = name.as_bytes();
	let plain = text
		.strip_prefix(b":lib")
		.and_then(|file| file.strip_suffix(b".a"))
		.unwrap_or(text);
	C_LIBRARY_LIST.contains(&plain)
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

fn unread(name: &OsStr) -> Undecided {
	Undecided::UnknownFile(format!("-l{name}", name = name.display()))
}
