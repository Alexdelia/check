use source::hidden_list;

const REPLACEMENT: u8 = b'?';

pub(crate) fn rust_code(content: &[u8]) -> Vec<u8> {
	let mut code = readable(content);
	let hidden_list = str::from_utf8(&code).map_or_default(hidden_list);
	for range in hidden_list {
		for byte in code.get_mut(range).unwrap_or_default() {
			if *byte != b'\n' {
				*byte = b' ';
			}
		}
	}
	code
}

fn readable(content: &[u8]) -> Vec<u8> {
	let mut readable = Vec::with_capacity(content.len());
	for chunk in content.utf8_chunks() {
		readable.extend_from_slice(chunk.valid().as_bytes());
		readable.extend(chunk.invalid().iter().map(|_| REPLACEMENT));
	}
	readable
}
