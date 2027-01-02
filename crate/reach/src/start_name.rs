pub(crate) const MAIN: &[u8] = b"main";
pub(crate) const START: &[u8] = b"_start";
const START_FILE_FUNCTION_LIST: [&[u8]; 4] = [
	b"__do_global_dtors_aux",
	b"frame_dummy",
	b"release_registered_frames",
	b"set_fast_math",
];
const START_FILE_NAME_LIST: [&[u8]; 12] = [
	b"_IO_stdin_used",
	b"__TMC_END__",
	b"__data_start",
	b"__dso_handle",
	b"__libc_csu_fini",
	b"__libc_csu_init",
	b"_dl_relocate_static_pie",
	b"_fini",
	b"_init",
	START,
	b"data_start",
	MAIN,
];

pub(crate) fn is_of_start_file(name: &[u8]) -> bool {
	START_FILE_NAME_LIST.contains(&name)
}

pub(crate) fn is_start_function_of_start_file(name: &[u8]) -> bool {
	START_FILE_FUNCTION_LIST.contains(&name)
}
