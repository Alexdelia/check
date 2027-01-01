use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

const COMPILED_BY_LINKER_PREFIX: &[u8] = b"-flto";
const DYNAMIC_NAME_LIST: [&[u8]; 3] = [b"Bdynamic", b"call_shared", b"dy"];
const INTERPRETER_NAME: &[u8] = b"dynamic-linker";
const NAME_FILE_OPTION_LIST: [&[u8]; 3] = [
	b"dynamic-list",
	b"export-dynamic-symbol-list",
	b"version-script",
];
const INPUT_NAME_LIST: [&[u8]; 16] = [
	b"(",
	b")",
	b"Bdynamic",
	b"Bstatic",
	b"as-needed",
	b"call_shared",
	b"dn",
	b"dy",
	b"end-group",
	b"no-as-needed",
	b"no-whole-archive",
	b"non_shared",
	b"pop-state",
	b"push-state",
	b"start-group",
	b"whole-archive",
];
const OUTPUT_NAME_LIST: [&[u8]; 6] = [
	b"Map",
	b"dependency-file",
	b"output",
	b"reproduce",
	b"time-trace-file",
	b"why-extract",
];
const RESPONSE_PREFIX: &[u8] = b"@";
const LIBRARY_OPTION: &[u8] = b"-l";
const REWIRING_NAME_LIST: [&[u8]; 15] = [
	b"dT",
	b"default-script",
	b"defsym",
	b"discard-all",
	b"just-symbols",
	b"plugin",
	b"plugin-opt",
	b"remap-inputs",
	b"remap-inputs-file",
	b"retain-symbols-file",
	b"script",
	b"specs",
	b"start-lib",
	b"wrap",
	b"x",
];
const SCRIPT_PREFIX: &[u8] = b"-T";
const STATIC_NAME_LIST: [&[u8]; 5] = [b"Bstatic", b"dn", b"non_shared", b"static", b"static-pie"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LibraryState {
	Dynamic,
	Restored,
	Saved,
	Static,
}

pub(crate) fn is_choice_of_input(argument: &[u8]) -> bool {
	argument.starts_with(LIBRARY_OPTION)
		|| named_value(argument).is_some_and(|(name, _)| INPUT_NAME_LIST.contains(&name))
}

pub(crate) fn is_rewiring(argument: &[u8]) -> bool {
	if argument.starts_with(RESPONSE_PREFIX) {
		return true;
	}
	let Some((name, _)) = named_value(argument) else {
		return false;
	};
	argument.starts_with(SCRIPT_PREFIX)
		|| argument.starts_with(COMPILED_BY_LINKER_PREFIX)
		|| REWIRING_NAME_LIST.contains(&name)
}

pub(crate) fn library_state(argument: &[u8]) -> Option<LibraryState> {
	match named_value(argument)?.0 {
		b"pop-state" => Some(LibraryState::Restored),
		b"push-state" => Some(LibraryState::Saved),
		name if DYNAMIC_NAME_LIST.contains(&name) => Some(LibraryState::Dynamic),
		name if STATIC_NAME_LIST.contains(&name) => Some(LibraryState::Static),
		_ => None,
	}
}

pub(crate) fn named_value(argument: &[u8]) -> Option<(&[u8], Option<&[u8]>)> {
	let option = argument.strip_prefix(b"-")?;
	let mut part_list = option
		.strip_prefix(b"-")
		.unwrap_or(option)
		.splitn(2, |byte| *byte == b'=');
	Some((part_list.next()?, part_list.next()))
}

pub(crate) fn read_file<'argument>(
	argument: &'argument [u8],
	is_file: &dyn Fn(&Path) -> bool,
) -> Option<(&'argument [u8], &'argument Path)> {
	let (name, value) = named_value(argument)?;
	let path = Path::new(OsStr::from_bytes(value?));
	let is_read = NAME_FILE_OPTION_LIST.contains(&name)
		|| !is_rewiring(argument) && !OUTPUT_NAME_LIST.contains(&name) && is_file(path);
	is_read.then_some((name, path))
}

pub(crate) fn takes_a_file(name: &[u8]) -> bool {
	name == INTERPRETER_NAME
		|| NAME_FILE_OPTION_LIST.contains(&name)
		|| OUTPUT_NAME_LIST.contains(&name)
}
