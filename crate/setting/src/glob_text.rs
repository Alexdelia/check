use std::path::Path;

const SIGN_LIST: [char; 9] = ['!', '*', ',', '?', '[', '\\', ']', '{', '}'];

pub(crate) fn literal_glob(path: &Path) -> Option<String> {
	let text = path.to_str().filter(|text| !text.is_empty())?;
	let mut glob = "/".to_owned();
	for letter in text.chars() {
		if SIGN_LIST.contains(&letter) {
			glob.push('\\');
		}
		glob.push(letter);
	}
	Some(glob)
}
