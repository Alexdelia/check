use reach::ProgramReach;

use crate::compiled::{Workshop, changed, reach, set};

const SOURCE: &str = "
.section .text.main,\"ax\",@progbits
.globl main
main: call _RNvCs1_4case4main
 ret
.section .text.case_main,\"ax\",@progbits
_RNvCs1_4case4main: lea _RNvCs1_4case4adds(%rip), %rdi
 lea _RNvCs1_4case5alone(%rip), %rsi
 lea _RNvCs3_3std4told(%rip), %rdx
 lea unnamed(%rip), %rcx
 call _RNvNtCs2_4test3cli10parse_opts
 ret
.section .text.parse_opts,\"ax\",@progbits
_RNvNtCs2_4test3cli10parse_opts: ret
.section .text.body_adds,\"ax\",@progbits
body_adds: mov $11, %eax
 ret
.section .text.body_alone,\"ax\",@progbits
body_alone: mov $12, %eax
 ret
.section .text.used,\"ax\",@progbits
used_by_std: mov $13, %eax
 ret
.section .text.nameless,\"ax\",@progbits
nameless: mov $14, %eax
 ret
.section .rodata.name,\"a\",@progbits
name_list: .ascii \"addsalonetold\"
.section .data.rel.ro.adds,\"aw\",@progbits
_RNvCs1_4case4adds: .quad name_list, 4, body_adds
.section .data.rel.ro.alone,\"aw\",@progbits
_RNvCs1_4case5alone: .quad name_list + 4, 5, body_alone
.section .data.rel.ro.told,\"aw\",@progbits
_RNvCs3_3std4told: .quad name_list + 9, 4, used_by_std
.section .data.rel.ro.unnamed,\"aw\",@progbits
unnamed: .quad name_list + 9, 4, nameless
";

fn inlined(from: &str, to: &str) -> ProgramReach {
	reach(&[&Workshop::new().assembled("part", &SOURCE.replacen(from, to, 1))])
}

#[test]
fn tests_are_found_when_the_harness_is_inlined_into_main() {
	let before = inlined("", "");
	let edited = inlined("$11", "$21");

	assert!(before.test_map.keys().eq(["adds", "alone"]));
	assert_eq!(changed(&before, &edited), set(&["adds"]));
	assert_eq!(before.main, edited.main);
}

#[test]
fn all_else_that_an_inlined_harness_uses_counts_for_the_start() {
	let before = inlined("", "");

	for (from, to) in [("$13", "$23"), ("$14", "$24")] {
		assert_ne!(before.main, inlined(from, to).main, "{from}");
	}
}

#[test]
fn function_with_the_name_of_the_harness_counts_when_no_test_is_handed_over() {
	let source = "
.section .text.main,\"ax\",@progbits
.globl main
main: call _RNvCs1_4case4main
 ret
.section .text.case_main,\"ax\",@progbits
_RNvCs1_4case4main: call _RNvCs2_4test9test_main
 ret
.section .text.test_main,\"ax\",@progbits
_RNvCs2_4test9test_main: mov $11, %eax
 ret
";
	let main = |text: &str| reach(&[&Workshop::new().assembled("part", text)]).main;

	assert_ne!(main(source), main(&source.replace("$11", "$21")));
}
