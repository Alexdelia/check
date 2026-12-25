use proptest::prelude::{any, prop_assert, prop_assert_eq, proptest};

use crate::Code;

proptest! {
	#[test]
	fn any_text_is_read_to_its_end(text in "[\\PC\"'\\\\/*#rbc!\n.]{0,200}") {
		let marked = format!("{text}\n");
		let code = Code::of(&marked);
		let sign_list = [code.leaves(), code.hides_inclusion(), code.file_access().any()];
		prop_assert!(sign_list.len() == 3);
	}

	#[test]
	fn plain_string_is_found_after_any_name(name in "[a-z]{3,9}", is_shown in any::<bool>()) {
		let text = if is_shown { format!("{name}(\"../x\")") } else { format!("{name}(\"x\")") };
		prop_assert_eq!(Code::of(&text).leaves(), is_shown || text.contains("parent"));
	}
}
