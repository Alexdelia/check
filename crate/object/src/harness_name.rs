use crate::screen_path;

const CRATE_NAME: &str = "test";
const ENTRY_MARK_LIST: [&[u8]; 2] = [b"parse_opts", b"test_main"];
const ENTRY_PREFIX_LIST: [&str; 2] = ["test::cli::parse_opts", "test::test_main"];
const HASH_MARK: &[u8] = b"Cs";
const MAIN: &str = "main";
const SEPARATOR: &str = "::";
const V0_PREFIX: &[u8] = b"_R";

pub(crate) fn has_harness_path(name: &[u8]) -> bool {
	ENTRY_MARK_LIST.iter().any(|mark| contains(name, mark))
		&& screen_path(name).is_some_and(|path| {
			ENTRY_PREFIX_LIST
				.iter()
				.any(|prefix| path.starts_with(prefix))
		})
}

#[must_use]
pub fn is_harness_call(caller: &[u8], entry: &[u8], is_defined: bool) -> bool {
	if !has_harness_path(entry) {
		return false;
	}
	let Some(path) = screen_path(caller) else {
		return false;
	};
	let Some((crate_name, MAIN)) = path.split_once(SEPARATOR) else {
		return false;
	};
	crate_mark(entry).map_or(crate_name != CRATE_NAME || !is_defined, |mark| {
		!contains(caller, mark)
	})
}

fn contains(name: &[u8], text: &[u8]) -> bool {
	name.windows(text.len()).any(|part| part == text)
}

fn crate_mark(name: &[u8]) -> Option<&[u8]> {
	let mut rest = name.strip_prefix(V0_PREFIX)?;
	while let [b'N', _, tail @ ..] = rest {
		rest = tail;
	}
	let end = rest.iter().position(|byte| *byte == b'_')?;
	rest.get(..=end).filter(|mark| mark.starts_with(HASH_MARK))
}
