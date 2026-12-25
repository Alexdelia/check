use crate::call::Call;
use crate::path_use::Moment;

const CREATES: &[u8] = b"O_CREAT";
const EMPTIES: &[u8] = b"O_TRUNC";
const FOLDER: &[u8] = b"O_DIRECTORY";
const LOOK_LIST: [&[u8]; 2] = [b"O_PATH", b"O_TMPFILE"];
const MAKES: &[u8] = b"O_EXCL";
const ONLY_WRITES: &[u8] = b"O_WRONLY";
const READS_AND_WRITES: &[u8] = b"O_RDWR";

pub(crate) fn is_creating(call: &Call<'_>) -> bool {
	call.name == b"creat" || call.mentions(CREATES)
}

pub(crate) fn is_folder_only(call: &Call<'_>) -> bool {
	call.mentions(FOLDER)
}

pub(crate) fn moment_list(call: &Call<'_>) -> &'static [Moment] {
	if LOOK_LIST.iter().any(|flag| call.mentions(flag)) {
		&[Moment::Stat]
	} else if is_creating(call) {
		moment_list_of_creation(call)
	} else {
		moment_list_of_existing(call)
	}
}

fn moment_list_of_creation(call: &Call<'_>) -> &'static [Moment] {
	if call.mentions(MAKES) {
		&[Moment::Absent, Moment::Write]
	} else if call.name == b"creat" || call.mentions(EMPTIES) {
		&[Moment::Write]
	} else if call.mentions(ONLY_WRITES) {
		&[Moment::Create, Moment::Keep]
	} else if call.mentions(READS_AND_WRITES) {
		&[Moment::Create, Moment::Read, Moment::Keep]
	} else {
		&[Moment::Create, Moment::Read]
	}
}

fn moment_list_of_existing(call: &Call<'_>) -> &'static [Moment] {
	if call.mentions(EMPTIES) {
		&[Moment::Exist, Moment::Write]
	} else if call.mentions(ONLY_WRITES) {
		&[Moment::Exist, Moment::Keep]
	} else if call.mentions(READS_AND_WRITES) {
		&[Moment::Read, Moment::Keep]
	} else if is_folder_only(call) {
		&[Moment::Stat]
	} else {
		&[Moment::Read]
	}
}
