use crate::library_name;
use crate::test_support::sample_program;

#[test]
fn library_tells_the_name_it_is_asked_for_by() {
	let mut file = sample_program();
	assert_eq!(library_name(&file.bytes()), None);

	file.section_list[2].link = 5;
	file.section_list[2].content = [14_u64, 7, 0, 0]
		.iter()
		.flat_map(|number| number.to_le_bytes())
		.collect();
	assert_eq!(library_name(&file.bytes()), Some(&b"shown"[..]));
	assert_eq!(library_name(b"INPUT(-lc)"), None);
}
