use rustix::thread::gettid;

use crate::watch::mapping::{holds, is_mapped};

const TEXT: &str =
	"00400000-00452000 r-xp 00000000 08:02 173521 /usr/bin/a b\n7ffc00000000-7ffc00001000 rw-p\n";

#[test]
fn address_inside_of_a_range_is_mapped() {
	for (address, expected) in [
		(0, false),
		(0x40_0000, true),
		(0x45_1fff, true),
		(0x45_2000, false),
		(0x7ffc_0000_0fff, true),
	] {
		assert_eq!(holds(TEXT, address), expected, "{address:x}");
	}
	assert!(!holds("", 0));
}

#[test]
fn own_text_is_mapped() {
	let own = gettid().as_raw_nonzero().get().cast_unsigned();
	assert!(is_mapped(own, u64::try_from(TEXT.as_ptr().addr()).unwrap()));
	assert!(!is_mapped(own, 0));
	assert!(is_mapped(u32::MAX, 0));
}
