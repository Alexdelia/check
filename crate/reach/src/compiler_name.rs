use object::is_mangled;

use crate::number_name::is_number_function;

const FAMILY_PREFIX_LIST: [&[u8]; 14] = [
	b"_Unwind_",
	b"__avx_resms64",
	b"__avx_savms64",
	b"__deregister_frame",
	b"__dfp_",
	b"__llvm_memcpy_element_unordered_atomic_",
	b"__llvm_memmove_element_unordered_atomic_",
	b"__llvm_memset_element_unordered_atomic_",
	b"__llvm_profile_",
	b"__morestack",
	b"__register_frame",
	b"__splitstack_",
	b"__sse_resms64",
	b"__sse_savms64",
];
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
const NAME_LIST: [&[u8]; 46] = [
	b"__clear_cache",
	b"__clz_tab",
	b"__cpu_features2",
	b"__cpu_indicator_init",
	b"__cpu_model",
	b"__emutls_get_address",
	b"__emutls_register_common",
	b"__enable_execute_stack",
	b"__eprintf",
	b"__frame_state_for",
	b"__fstat",
	b"__gcc_bcmp",
	b"__gcc_nested_func_ptr_created",
	b"__gcc_nested_func_ptr_deleted",
	b"__gcc_personality_v0",
	b"__gnu_f2h_ieee",
	b"__gnu_h2f_ieee",
	b"__hardcfr_check",
	b"__lstat",
	b"__mknod",
	b"__popcount_tab",
	b"__pthread_atfork",
	b"__rust_probestack",
	b"__sfp_handle_exceptions",
	b"__stack_chk_fail_local",
	b"__stat",
	b"__strub_enter",
	b"__strub_leave",
	b"__strub_update",
	b"__udiv_w_sdiv",
	b"at_quick_exit",
	b"atexit",
	b"fstat",
	b"fstat64",
	b"fstatat",
	b"fstatat64",
	b"isinfd128",
	b"isinfd32",
	b"isinfd64",
	b"lstat",
	b"lstat64",
	b"mknod",
	b"mknodat",
	b"pthread_atfork",
	b"stat",
	b"stat64",
];
const SHOWN_NAME_LIST: [&[u8]; 13] = [
	b"__rdl_alloc",
	b"__rdl_alloc_zeroed",
	b"__rdl_dealloc",
	b"__rdl_oom",
	b"__rdl_realloc",
	b"__rg_oom",
	b"__rust_drop_panic",
	b"__rust_foreign_exception",
	b"__rust_panic_cleanup",
	b"__rust_start_panic",
	b"rust_begin_unwind",
	b"rust_eh_personality",
	b"rust_panic",
];

pub(crate) fn is_of_compiler(name: &[u8], is_shown: bool) -> bool {
	is_mangled(name)
		|| SHOWN_NAME_LIST.contains(&name)
		|| is_number_function(name, is_shown)
		|| !is_shown
			&& (NAME_LIST.contains(&name)
				|| is_math_function(name)
				|| FAMILY_PREFIX_LIST
					.iter()
					.any(|prefix| name.starts_with(prefix)))
}

fn is_math_function(name: &[u8]) -> bool {
	MATH_SUFFIX_LIST.iter().any(|suffix| {
		name.strip_suffix(*suffix)
			.is_some_and(|plain| MATH_NAME_LIST.contains(&plain))
	})
}
