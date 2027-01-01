use crate::compiler_name::is_of_compiler;

#[test]
fn name_of_the_compiler_is_told_from_one_of_a_library() {
	for name in [
		"__umodti3",
		"__mulsc3",
		"__truncdfbf2",
		"__start_items",
		"__gnu_h2f_ieee",
		"floor",
		"fmaximum_numf128",
		"roundf",
		"atexit",
		"__llvm_profile_runtime",
		"__rdl_alloc",
		"__rg_oom",
		"rust_begin_unwind",
		"rust_panic",
		"_Unwind_Resume",
		"_RNvCs1_4core3one",
	] {
		assert!(is_of_compiler(name.as_bytes()), "{name}");
	}
	for name in [
		"value",
		"__value",
		"floors",
		"sin",
		"malloc",
		"_ZN3own5valueEv",
		"statistic",
		"rust_value",
		"",
	] {
		assert!(!is_of_compiler(name.as_bytes()), "{name}");
	}
}
