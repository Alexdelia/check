pub(crate) fn descriptor(path: &[u8]) -> Vec<u8> {
	escaped(path, b"<>")
}

fn escaped(text: &[u8], octal_list: &[u8]) -> Vec<u8> {
	let mut printed = Vec::new();
	let mut rest = text;
	while let Some((&byte, after)) = rest.split_first() {
		let is_before_digit = after.first().is_some_and(u8::is_ascii_digit);
		rest = after;
		match byte {
			b'\t' => printed.extend(b"\\t"),
			b'\n' => printed.extend(b"\\n"),
			b'\r' => printed.extend(b"\\r"),
			0x0B => printed.extend(b"\\v"),
			0x0C => printed.extend(b"\\f"),
			b'"' | b'\\' => printed.extend([b'\\', byte]),
			b' '..=b'~' if !octal_list.contains(&byte) => printed.push(byte),
			_ if is_before_digit => printed.extend(format!("\\{byte:03o}").bytes()),
			_ => printed.extend(format!("\\{byte:o}").bytes()),
		}
	}
	printed
}

pub(crate) fn quoted(text: &[u8]) -> Vec<u8> {
	[b"\"".as_slice(), &escaped(text, b""), b"\""].concat()
}
