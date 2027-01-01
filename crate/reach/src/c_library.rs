use object::{Digest, Encoder, LinkedProgram};

use crate::atom_graph::AtomGraph;

const LOOKUP_NAME_LIST: [&[u8]; 4] = [b"dl_iterate_phdr", b"dlopen", b"dlsym", b"dlvsym"];

const COMPILER_LIBRARY_LIST: [&[u8]; 2] = [b"libatomic.so.1", b"libstdc++.so.6"];
const MAIN_NAME_LIST: [&[u8]; 3] = [b"libc.musl-x86_64.so.1", b"libc.so", b"libc.so.6"];
const NAME_LIST: [&[u8]; 11] = [
	b"ld-linux-x86-64.so.2",
	b"ld-musl-x86_64.so.1",
	b"libc.musl-x86_64.so.1",
	b"libc.so",
	b"libc.so.6",
	b"libdl.so.2",
	b"libgcc_s.so.1",
	b"libm.so.6",
	b"libpthread.so.0",
	b"librt.so.1",
	b"libutil.so.1",
];

pub(crate) fn counts_as_a_whole(program: &LinkedProgram<'_>, graph: &AtomGraph<'_>) -> bool {
	has_other_library(program) || looks_names_up(graph)
}

fn has_other_library(program: &LinkedProgram<'_>) -> bool {
	program
		.needed_list
		.iter()
		.any(|name| !NAME_LIST.contains(name))
}

pub(crate) fn is_of_toolchain(name: &[u8]) -> bool {
	NAME_LIST.contains(&name) || COMPILER_LIBRARY_LIST.contains(&name)
}

pub(crate) fn has_shared_c_library(program: &LinkedProgram<'_>) -> bool {
	program
		.needed_list
		.iter()
		.any(|name| MAIN_NAME_LIST.contains(name))
}

fn looks_names_up(graph: &AtomGraph<'_>) -> bool {
	let lookup_list = LOOKUP_NAME_LIST.map(Digest::of);
	graph
		.table_list()
		.iter()
		.flat_map(|table| &table.name_list)
		.any(|name| lookup_list.contains(name))
}

pub(crate) fn needed_digest(program: &LinkedProgram<'_>) -> Digest {
	let mut encoder = Encoder::default();
	encoder.restart("needed");
	for name in &program.needed_list {
		encoder.push_byte_list(name);
	}
	encoder.digest()
}
