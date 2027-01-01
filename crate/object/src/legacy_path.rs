const ESCAPE_LIST: [(&str, &str); 8] = [
	("$BP$", "*"),
	("$C$", ","),
	("$GT$", ">"),
	("$LP$", "("),
	("$LT$", "<"),
	("$RF$", "&"),
	("$RP$", ")"),
	("$SP$", "@"),
];
const HEX_RADIX: u32 = 16;
const SEPARATOR: &str = "::";

pub(crate) fn legacy_path(body: &[u8]) -> Option<String> {
	let mut rest = str::from_utf8(body).ok()?;
	let mut part_list = Vec::new();
	while !rest.is_empty() {
		let digit = rest.find(|letter: char| !letter.is_ascii_digit())?;
		let (size, tail) = rest.split_at_checked(digit)?;
		let (part, next) = tail.split_at_checked(size.parse().ok()?)?;
		part_list.push(plain(part));
		rest = next;
	}
	(!part_list.is_empty()).then(|| part_list.join(SEPARATOR))
}

fn plain(part: &str) -> String {
	let mut rest = part
		.strip_prefix('_')
		.filter(|tail| tail.starts_with('$'))
		.unwrap_or(part);
	let mut found = String::with_capacity(rest.len());
	while let Some(letter) = rest.chars().next() {
		if let Some(tail) = rest.strip_prefix("..") {
			found.push_str(SEPARATOR);
			rest = tail;
		} else if let Some((text, tail)) = ESCAPE_LIST
			.iter()
			.find_map(|(escape, text)| Some((text, rest.strip_prefix(escape)?)))
		{
			found.push_str(text);
			rest = tail;
		} else if let Some((code, tail)) = unicode(rest) {
			found.push(code);
			rest = tail;
		} else {
			found.push(letter);
			rest = rest.get(letter.len_utf8()..).unwrap_or_default();
		}
	}
	found
}

fn unicode(rest: &str) -> Option<(char, &str)> {
	let (code, tail) = rest.strip_prefix("$u")?.split_once('$')?;
	let letter = char::from_u32(u32::from_str_radix(code, HEX_RADIX).ok()?)?;
	Some((letter, tail))
}
