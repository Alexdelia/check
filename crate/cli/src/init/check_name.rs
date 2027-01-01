pub(crate) fn check_name(wanted: &str) -> String {
	let name: String = wanted
		.to_lowercase()
		.chars()
		.map(|letter| {
			if letter.is_ascii_alphanumeric() || letter == '_' {
				letter
			} else {
				'-'
			}
		})
		.collect();
	name.trim_matches(['-', '_']).to_owned()
}
