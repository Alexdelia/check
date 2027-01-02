use crate::compiler_name::is_of_compiler;

const OLD_C_LIBRARY: &str = "__fstat __lstat __mknod __pthread_atfork __stack_chk_fail_local
	__stat at_quick_exit atexit fstat fstat64 fstatat fstatat64 lstat lstat64 mknod mknodat
	pthread_atfork stat stat64";
const RUNTIME: &str = "_Unwind_Resume __absvti2 __addtf3 __ashlti3 __bswapdi2 __clear_cache
	__clrsbdi2 __clzti2 __cmpti2 __cpu_indicator_init __cpu_model __deregister_frame __divhc3
	__divmodbitint4 __divmodti4 __divxc3 __emutls_get_address __enable_execute_stack
	__extendbfsf2 __extendhfxf2 __ffsti2 __fixdfbitint __fixdfti __fixunsxfti __fixxfti
	__floatbitintbf __floatdidf __floattixf __floatundidf __floatuntihf __gcc_personality_v0
	__gedf2 __gnu_h2f_ieee __llvm_profile_runtime __lshrti3 __modti3 __mulbitint3 __muldc3
	__mulodi4 __muloti4 __mulvti3 __negti2 __negvdi2 __paritydi2 __popcountti2 __powidf2
	__register_frame_info __rust_i128_addo __rust_mulhc3 __rust_u128_mulo __subvdi3 __truncdfbf2
	__trunctfxf2 __ucmpti2 __udivmodti4 __udivti3 __umodti3 __unordtf2 floor fmaximum_numf128
	roundf";
const SHOWN: &str = "__bid128_add __bid_adddd3 __bid_extendsfdd2 __bid_fixunstddi
	__bid_floatunssidd __bid_unordsd2 __binary64_to_bid128 __rdl_alloc __rg_oom
	_RNvCs1_4core3one rust_begin_unwind rust_eh_personality rust_panic";

#[test]
fn hidden_name_of_the_compiler_is_told_from_one_of_a_library() {
	for name in [OLD_C_LIBRARY, RUNTIME, SHOWN]
		.into_iter()
		.flat_map(str::split_whitespace)
	{
		assert!(is_of_compiler(name.as_bytes(), false), "{name}");
	}
	for name in [
		"",
		"_ZN3own5valueEv",
		"__add",
		"__cpu_count_all",
		"__div3",
		"__gnu_value",
		"__libc_value",
		"__llvm_value",
		"__log_printf",
		"__my_multi",
		"__rust_value",
		"__start_engine",
		"__value",
		"floors",
		"malloc",
		"rust_value",
		"sin",
		"statistic",
		"value",
	] {
		assert!(!is_of_compiler(name.as_bytes(), false), "{name}");
	}
}

#[test]
fn name_that_the_compiler_hides_is_of_a_library_when_it_is_shown() {
	for name in SHOWN.split_whitespace() {
		assert!(is_of_compiler(name.as_bytes(), true), "{name}");
	}
	for name in [OLD_C_LIBRARY, RUNTIME]
		.into_iter()
		.flat_map(str::split_whitespace)
	{
		assert!(!is_of_compiler(name.as_bytes(), true), "{name}");
	}
}
