use crate::is_harness_call;

const LEGACY_ENTRY: &str = "_ZN4test16test_main_static17h0123456789abcdefE";
const LEGACY_MAIN: &str = "_ZN4case4main17h0123456789abcdefE";
const LEGACY_NAMESAKE: &str = "_ZN4test4main17h0123456789abcdefE";
const V0_ENTRY: &str = "_RNvCsbbbbbbbbbbb_4test16test_main_static";
const V0_INNER: &str = "_RNvNtCsbbbbbbbbbbb_4test3cli10parse_opts";
const V0_MAIN: &str = "_RNvCsaaaaaaaaaaa_4cases_4main";
const V0_NAMESAKE: &str = "_RNvCsaaaaaaaaaaa_4tests_4main";

fn calls(caller: &str, entry: &str, is_defined: bool) -> bool {
	is_harness_call(caller.as_bytes(), entry.as_bytes(), is_defined)
}

#[test]
fn main_that_calls_the_test_crate_is_the_harness() {
	for caller in [LEGACY_MAIN, V0_MAIN, V0_NAMESAKE] {
		for entry in [LEGACY_ENTRY, V0_ENTRY, V0_INNER] {
			assert!(calls(caller, entry, false), "{caller} {entry}");
		}
	}
	assert!(calls(LEGACY_NAMESAKE, LEGACY_ENTRY, false));
	assert!(calls(V0_MAIN, V0_ENTRY, true));
}

#[test]
fn function_of_a_crate_with_the_same_name_is_no_harness() {
	let own = "_RNvCsaaaaaaaaaaa_4test9test_main";
	let handed = "_RINvCsccccccccccc_3std5spawnNvCsaaaaaaaaaaa_4test9test_mainE";

	for (caller, entry) in [
		(V0_NAMESAKE, own),
		(handed, own),
		(LEGACY_NAMESAKE, LEGACY_ENTRY),
		("_RNvCsbbbbbbbbbbb_4test16test_main_static", V0_INNER),
		(V0_MAIN, "_RNvCsaaaaaaaaaaa_4case9test_main"),
		("main", V0_ENTRY),
	] {
		assert!(!calls(caller, entry, true), "{caller} {entry}");
	}
}
