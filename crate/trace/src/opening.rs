use crate::call::Call;
use crate::path_use::Moment;

const CREATES: &[u8] = b"O_CREAT";
const FOLDER: &[u8] = b"O_DIRECTORY";
const OVERWRITE_LIST: [&[u8]; 3] = [b"O_EXCL", b"O_TRUNC", b"O_WRONLY"];
const LOOK_LIST: [&[u8]; 2] = [b"O_PATH", b"O_TMPFILE"];

pub(crate) fn is_creating(call: &Call<'_>) -> bool {
	call.name == b"creat" || call.mentions(CREATES)
}

pub(crate) fn is_folder_only(call: &Call<'_>) -> bool {
	call.mentions(FOLDER)
}

pub(crate) fn moment_list(call: &Call<'_>) -> &'static [Moment] {
	let mentions_any = |list: &[&[u8]]| list.iter().any(|flag| call.mentions(flag));
	if mentions_any(&LOOK_LIST) {
		&[Moment::Stat]
	} else if call.name == b"creat" || mentions_any(&OVERWRITE_LIST) {
		&[Moment::Write]
	} else if call.mentions(b"O_RDWR") {
		if is_creating(call) {
			&[Moment::Create, Moment::Read, Moment::Write]
		} else {
			&[Moment::Read, Moment::Write]
		}
	} else if is_folder_only(call) {
		&[Moment::Stat]
	} else if is_creating(call) {
		&[Moment::Create, Moment::Read]
	} else {
		&[Moment::Read]
	}
}
