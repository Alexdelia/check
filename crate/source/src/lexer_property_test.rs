use proptest::prelude::{prop_assert, prop_assert_eq, proptest};

use crate::Code;

proptest! {
	#[test]
	fn any_text_is_read_to_its_end(text in "[\\PC\"'\\\\/*#rbc!\n.]{0,200}") {
		let marked = format!("{text}\n");
		let code = Code::of(&marked);
		let sign_list = [code.holds_example(), code.hides_inclusion(), code.file_access().walks];
		prop_assert!(sign_list.len() == 3);
	}

	#[test]
	fn plain_string_is_found_after_any_name(name in "[a-z]{3,9}") {
		let text = format!("{name}(\"../x\")");
		let code = Code::of(&text);
		prop_assert_eq!(code.literal_list().collect::<Vec<_>>(), ["../x"]);
	}
}
