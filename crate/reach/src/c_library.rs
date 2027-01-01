use object::{Digest, Encoder, LinkedProgram};

const NAME_LIST: [&[u8]; 10] = [
	b"ld-linux-x86-64",
	b"ld-musl-x86_64",
	b"libc",
	b"libc.musl-x86_64",
	b"libdl",
	b"libgcc_s",
	b"libm",
	b"libpthread",
	b"librt",
	b"libutil",
];
const SHARED_MARK: &[u8] = b".so";

pub(crate) fn has_other_library(program: &LinkedProgram<'_>) -> bool {
	!program.needed_list.iter().all(|name| is_of_c_library(name))
}

fn is_of_c_library(name: &[u8]) -> bool {
	name.windows(SHARED_MARK.len())
		.position(|part| part == SHARED_MARK)
		.and_then(|at| name.get(..at))
		.is_some_and(|start| NAME_LIST.contains(&start))
}

pub(crate) fn needed_digest(program: &LinkedProgram<'_>) -> Digest {
	let mut encoder = Encoder::default();
	encoder.restart("needed");
	for name in &program.needed_list {
		encoder.push_byte_list(name);
	}
	encoder.digest()
}
