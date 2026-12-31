use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

const FIELD_SEPARATOR: u8 = b':';
const HOME_FIELD: usize = 5;
const LINE_END: u8 = b'\n';
const USER_FIELD: usize = 2;

#[must_use]
pub fn account_home(account_list: &[u8], user: u32) -> Option<PathBuf> {
	let wanted = user.to_string();
	account_list
		.split(|byte| *byte == LINE_END)
		.map(|line| {
			line.split(|byte| *byte == FIELD_SEPARATOR)
				.collect::<Vec<_>>()
		})
		.find(|field_list| {
			field_list
				.get(USER_FIELD)
				.is_some_and(|known| *known == wanted.as_bytes())
		})
		.and_then(|field_list| field_list.get(HOME_FIELD).copied())
		.map(|home| PathBuf::from(OsStr::from_bytes(home)))
		.filter(|home| home.is_absolute())
}
