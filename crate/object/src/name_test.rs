use crate::{is_mangled, screen_path, without_crate_hash};

const DIGIT_LIST: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

fn link_to(place: usize) -> String {
	let number = place.strict_sub(1);
	let digit_list = [62_usize.pow(3), 62_usize.pow(2), 62, 1]
		.map(|unit| char::from(DIGIT_LIST[number.strict_div(unit).strict_rem(62)]));
	format!("B{digits}_", digits = String::from_iter(digit_list))
}

fn name_with_a_chain_of(count: usize) -> String {
	let size = count.strict_mul(6).strict_add(1);
	let head = format!("IC{size}_");
	let mut chain = "p".to_owned();
	let mut last = head.len();
	for _ in 0..count {
		let place = head.len().strict_add(chain.len());
		chain.push_str(&link_to(last));
		last = place;
	}
	format!("_R{head}{chain}K{end}E", end = link_to(last))
}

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

#[test]
fn long_chain_of_links_in_a_name_ends() {
	let short = name_with_a_chain_of(3);
	assert!(screen_path(short.as_bytes()).is_some(), "{short}");
	assert_eq!(screen_path(name_with_a_chain_of(200_000).as_bytes()), None);
}

#[test]
fn long_name_full_of_crate_marks_is_shortened_at_once() {
	let name = format!(
		"_RC{size}_{text}",
		size = 400_000_u32,
		text = "Cs".repeat(200_000)
	);

	assert_eq!(*without_crate_hash(name.as_bytes()), *name.as_bytes());
}
