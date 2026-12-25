const UNIT_LIST: [(&str, u64); 8] = [
	("", 1),
	("B", 1),
	("GB", 1_000_000_000),
	("GiB", 1 << 30),
	("KB", 1_000),
	("KiB", 1 << 10),
	("MB", 1_000_000),
	("MiB", 1 << 20),
];

pub(super) fn byte_size(text: &str) -> Option<u64> {
	let digit_count = text.bytes().take_while(u8::is_ascii_digit).count();
	let (amount, unit) = text.split_at_checked(digit_count)?;
	let (_, factor) = UNIT_LIST
		.into_iter()
		.find(|&(name, _)| name.eq_ignore_ascii_case(unit.trim_start()))?;
	amount
		.parse::<u64>()
		.ok()?
		.checked_mul(factor)
		.filter(|&size| size > 0)
}
