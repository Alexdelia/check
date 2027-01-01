use object::is_mangled;

const MATH_NAME_LIST: [&[u8]; 19] = [
	b"cbrt",
	b"ceil",
	b"copysign",
	b"fabs",
	b"fdim",
	b"floor",
	b"fma",
	b"fmax",
	b"fmaximum",
	b"fmaximum_num",
	b"fmin",
	b"fminimum",
	b"fminimum_num",
	b"fmod",
	b"rint",
	b"round",
	b"roundeven",
	b"sqrt",
	b"trunc",
];
const MATH_SUFFIX_LIST: [&[u8]; 4] = [b"", b"f", b"f128", b"f16"];
const NAME_LIST: [&[u8]; 33] = [
	b"_DYNAMIC",
	b"_GLOBAL_OFFSET_TABLE_",
	b"_IO_stdin_used",
	b"_TLS_MODULE_BASE_",
	b"__TMC_END__",
	b"__bss_start",
	b"__clear_cache",
	b"__data_start",
	b"__dso_handle",
	b"__ehdr_start",
	b"__executable_start",
	b"__gcc_personality_v0",
	b"_edata",
	b"_end",
	b"_fini",
	b"_init",
	b"_start",
	b"at_quick_exit",
	b"atexit",
	b"data_start",
	b"fstat",
	b"fstat64",
	b"fstatat",
	b"fstatat64",
	b"lstat",
	b"lstat64",
	b"main",
	b"pthread_atfork",
	b"rust_begin_unwind",
	b"rust_eh_personality",
	b"rust_panic",
	b"stat",
	b"stat64",
];
const NUMBER_KIND_LIST: [&[u8]; 14] = [
	b"bf", b"dc", b"df", b"di", b"hc", b"hf", b"sc", b"sf", b"si", b"tc", b"tf", b"ti", b"xc",
	b"xf",
];
const NUMBER_PREFIX: &[u8] = b"__";
const PREFIX_LIST: [&[u8]; 14] = [
	b"_Unwind_",
	b"__cpu_",
	b"__fini_array_",
	b"__gnu_",
	b"__init_array_",
	b"__libc_",
	b"__llvm_",
	b"__preinit_array_",
	b"__rdl_",
	b"__rg_",
	b"__rust_",
	b"__stack_chk_",
	b"__start_",
	b"__stop_",
];

pub(crate) fn is_of_compiler(name: &[u8]) -> bool {
	is_mangled(name)
		|| is_math_function(name)
		|| is_number_function(name)
		|| NAME_LIST.contains(&name)
		|| PREFIX_LIST.iter().any(|prefix| name.starts_with(prefix))
}

fn is_math_function(name: &[u8]) -> bool {
	MATH_SUFFIX_LIST.iter().any(|suffix| {
		name.strip_suffix(*suffix)
			.is_some_and(|plain| MATH_NAME_LIST.contains(&plain))
	})
}

fn is_number_function(name: &[u8]) -> bool {
	let Some(body) = name.strip_prefix(NUMBER_PREFIX) else {
		return false;
	};
	let kind = match body {
		[before @ .., b'2'..=b'4'] => before,
		whole => whole,
	};
	NUMBER_KIND_LIST.iter().any(|end| kind.ends_with(end))
}
