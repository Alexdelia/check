use crate::{is_mangled, screen_path, without_crate_hash};

#[test]
fn path_is_read_from_both_kinds_of_names() {
	let case_list = [
		("_RNvNtCs1234567890_4case5tests3sum", "case::tests::sum"),
		("_RINvCs1234567890_4case5widthmEB2_", "case::width"),
		(
			"_RNCNvCs1234567890_4case5outer0B3_",
			"case::outer::{closure}",
		),
		("_ZN4case5tests3sum17h0123456789abcdefE", "case::tests::sum"),
		(
			"_ZN44_$LT$case..Square$u20$as$u20$case..Shape$GT$4area17h0123456789abcdefE",
			"<case::Square as case::Shape>::area",
		),
	];
	for (name, path) in case_list {
		assert!(is_mangled(name.as_bytes()), "{name}");
		assert_eq!(screen_path(name.as_bytes()).as_deref(), Some(path));
	}
}

#[test]
fn foreign_or_broken_name_has_no_path() {
	for name in ["main", "_ZNSt6vectorIiE4sizeEv", "_Rust", ""] {
		assert!(!is_mangled(name.as_bytes()), "{name}");
		assert_eq!(screen_path(name.as_bytes()), None, "{name}");
	}
	let ring = format!("_RI{many}", many = "B_".repeat(9));
	assert_eq!(screen_path(ring.as_bytes()), None);
	let deep = format!("_RM{many}", many = "S".repeat(100_000));
	assert_eq!(screen_path(deep.as_bytes()), None);
}

#[test]
fn hash_of_the_crate_is_left_out() {
	let short = |name: &str| String::from_utf8(without_crate_hash(name.as_bytes()).into()).unwrap();

	assert_eq!(
		short("_RNvCsaaaaaaaaaaa_4case3sum"),
		short("_RNvCsbbbbbbbbb_4case3sum")
	);
	assert_ne!(
		short("_RNvCsaaaaaaaaaaa_4case3sum"),
		short("_RNvCsaaaaaaaaaaa_4case3add")
	);
	assert_eq!(
		short("_ZN4case3sum17h0123456789abcdefE"),
		short("_ZN4case3sum17hfedcba9876543210E")
	);
	assert_eq!(short("plain"), "plain");
}
