pub(crate) fn archive_file(member_list: &[(&str, &[u8])]) -> Vec<u8> {
	let mut file = b"!<arch>\n".to_vec();
	for (name, content) in member_list {
		let size = content.len();
		let header = format!(
			"{name:<16}{zero:<12}{zero:<6}{zero:<6}{mode:<8}{size:<10}`\n",
			zero = 0_u8,
			mode = 644_u16
		);
		file.extend(header.as_bytes());
		file.extend(*content);
		if !size.is_multiple_of(2) {
			file.push(b'\n');
		}
	}
	file
}
