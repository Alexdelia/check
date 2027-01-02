const DECIMAL_PREFIX: &[u8] = b"bid_";
const DECIMAL_LIBRARY_PREFIX_LIST: [&[u8]; 8] = [
	b"__bid128_",
	b"__bid32_",
	b"__bid64_",
	b"__bid80_",
	b"__binary128_to_bid",
	b"__binary32_to_bid",
	b"__binary64_to_bid",
	b"__binary80_to_bid",
];
const KIND_LIST: [&[u8]; 18] = [
	b"bf", b"bitint", b"dc", b"dd", b"df", b"di", b"hc", b"hf", b"sc", b"sd", b"sf", b"si", b"tc",
	b"td", b"tf", b"ti", b"xc", b"xf",
];
const MOST_KIND: usize = 2;
const OPERATION_LIST: [&[u8]; 43] = [
	b"absv",
	b"add",
	b"addv",
	b"ashl",
	b"ashr",
	b"bswap",
	b"clrsb",
	b"clz",
	b"cmp",
	b"ctz",
	b"div",
	b"divmod",
	b"eq",
	b"extend",
	b"ffs",
	b"fix",
	b"fixuns",
	b"float",
	b"floatun",
	b"floatuns",
	b"ge",
	b"gt",
	b"le",
	b"lshr",
	b"lt",
	b"mod",
	b"mul",
	b"mulo",
	b"mulv",
	b"ne",
	b"neg",
	b"negv",
	b"parity",
	b"popcount",
	b"powi",
	b"sub",
	b"subv",
	b"trunc",
	b"ucmp",
	b"udiv",
	b"udivmod",
	b"umod",
	b"unord",
];
const PREFIX: &[u8] = b"__";
const RUST_OPERATION_LIST: [&[u8]; 7] =
	[b"add", b"addo", b"mulo", b"sub", b"subo", b"shlo", b"shro"];
const RUST_PREFIX_LIST: [&[u8]; 2] = [b"__rust_i128_", b"__rust_u128_"];
const RUST_SHARED_PREFIX: &[u8] = b"rust_";

pub(crate) fn is_number_function(name: &[u8], is_shown: bool) -> bool {
	let is_decimal = DECIMAL_LIBRARY_PREFIX_LIST
		.iter()
		.any(|prefix| name.starts_with(prefix));
	let is_wide = RUST_PREFIX_LIST.iter().any(|prefix| {
		name.strip_prefix(*prefix)
			.is_some_and(|operation| RUST_OPERATION_LIST.contains(&operation))
	});
	let Some(body) = name.strip_prefix(PREFIX) else {
		return false;
	};
	is_decimal
		|| body
			.strip_prefix(DECIMAL_PREFIX)
			.is_some_and(is_operation_of_kind)
		|| !is_shown
			&& (is_wide
				|| is_operation_of_kind(body.strip_prefix(RUST_SHARED_PREFIX).unwrap_or(body)))
}

fn is_operation_of_kind(body: &[u8]) -> bool {
	let plain = match body {
		[before @ .., b'2'..=b'4'] => before,
		whole => whole,
	};
	OPERATION_LIST
		.iter()
		.filter_map(|operation| plain.strip_prefix(*operation))
		.any(|kind| is_kind_list(kind, MOST_KIND))
}

fn is_kind_list(text: &[u8], most: usize) -> bool {
	KIND_LIST
		.iter()
		.filter_map(|kind| text.strip_prefix(*kind))
		.any(|rest| rest.is_empty() || most > 1 && is_kind_list(rest, most.saturating_sub(1)))
}
