use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};

const SEED_FLAG: &[u8] = b"-frandom-seed=";
const SEED_LENGTH: usize = 10;
const SPACE: u8 = b' ';

pub(crate) fn without_random_seed(flag_text: &OsStr) -> Option<OsString> {
	let kept = flag_text
		.as_bytes()
		.split(|byte| *byte == SPACE)
		.filter(|flag| !is_store_seed(flag))
		.collect::<Vec<_>>()
		.join(&SPACE);
	(!kept.trim_ascii().is_empty()).then(|| OsString::from_vec(kept))
}

fn is_store_seed(flag: &[u8]) -> bool {
	flag.strip_prefix(SEED_FLAG).is_some_and(|seed| {
		seed.len() == SEED_LENGTH
			&& seed
				.iter()
				.all(|byte| byte.is_ascii_digit() || byte.is_ascii_lowercase())
	})
}
