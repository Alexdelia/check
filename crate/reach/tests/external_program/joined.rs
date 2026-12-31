use std::fmt::Write as _;

use reach::ProgramReach;

use crate::compiled::{Workshop, changed, reach, set};

const HARNESS: &str = "
.section .text.main,\"ax\",@progbits
.globl main
main: call _RNvCs1_4case4main
 ret
.section .text.case_main,\"ax\",@progbits
_RNvCs1_4case4main: lea table(%rip), %rdi
 mov $TEST_COUNT, %esi
 call _RNvCs2_4test18test_main_env_args
 ret
.section .text.test_main_env_args,\"ax\",@progbits
_RNvCs2_4test18test_main_env_args: lea usage(%rip), %rdi
 call _RNvCs2_4test15test_main_inner
 ret
.section .text.test_main_inner,\"ax\",@progbits
_RNvCs2_4test15test_main_inner: ret
.section .rodata.usage_text,\"a\",@progbits
usage_text: .ascii \"usage\"
.section .data.rel.ro.usage,\"aw\",@progbits
usage: .quad usage_text
 .quad 5
";

fn joined(name: &str, test_list: &[(&str, u32)]) -> ProgramReach {
	let mut source = HARNESS.replace("TEST_COUNT", &test_list.len().to_string());
	let mut table = ".section .data.rel.ro.table,\"aw\",@progbits\ntable:\n".to_owned();
	for (test, value) in test_list {
		let size = test.len();
		writeln!(table, " .quad _RNvCs1_4case{size}{test}").unwrap();
		write!(
			source,
			".section .text.{test},\"ax\",@progbits
body_{test}: mov ${value}, %eax
 ret
.section .rodata.{test},\"a\",@progbits
text_{test}: .ascii \"{test}\"
.section .data.rel.ro.{test},\"aw\",@progbits
_RNvCs1_4case{size}{test}: .quad text_{test}
 .quad {size}
 .quad body_{test}
"
		)
		.unwrap();
	}
	reach(&[&Workshop::new().assembled(name, &format!("{source}{table}"))])
}

#[test]
fn tests_are_found_in_an_object_that_holds_the_harness_too() {
	let before = joined("before", &[("adds", 1), ("alone", 2)]);
	let edited = joined("edited", &[("adds", 3), ("alone", 2)]);
	let longer = joined("longer", &[("adds", 1), ("alone", 2), ("new", 4)]);

	assert!(before.test_map.keys().eq(["adds", "alone"]));
	assert_eq!(changed(&before, &edited), set(&["adds"]));
	assert_eq!(before.main, edited.main);
	assert_eq!(before.main, longer.main);
	assert_eq!(before.root, longer.root);
}

#[test]
fn all_that_the_harness_uses_counts_for_the_start() {
	let extra = |value: u32| {
		let call = "call extra\n call _RNvCs2_4test18test_main_env_args";
		let body =
			format!(".section .text.extra,\"ax\",@progbits\nextra: mov ${value}, %eax\n ret\n");
		let source = HARNESS
			.replace("call _RNvCs2_4test18test_main_env_args", call)
			.replace("TEST_COUNT", "0");
		let table = ".section .data.rel.ro.table,\"aw\",@progbits\ntable: .quad 0\n";
		reach(&[&Workshop::new().assembled("part", &format!("{source}{body}{table}"))]).main
	};

	assert_eq!(extra(1), extra(1));
	assert_ne!(extra(1), extra(2));
}
