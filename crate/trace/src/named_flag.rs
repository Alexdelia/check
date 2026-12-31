use rustix::fs::OFlags;

use crate::call::Call;

const FLAG_LIST: [(&[u8], OFlags); 8] = [
	(b"O_CREAT", OFlags::CREATE),
	(b"O_DIRECTORY", OFlags::DIRECTORY),
	(b"O_EXCL", OFlags::EXCL),
	(b"O_PATH", OFlags::PATH),
	(b"O_RDWR", OFlags::RDWR),
	(b"O_TMPFILE", OFlags::TMPFILE),
	(b"O_TRUNC", OFlags::TRUNC),
	(b"O_WRONLY", OFlags::WRONLY),
];
const FLAG_OF_CREAT: OFlags = OFlags::CREATE.union(OFlags::TRUNC).union(OFlags::WRONLY);

pub(crate) fn opening_flag(call: &Call<'_>) -> OFlags {
	if call.name == b"creat" {
		return FLAG_OF_CREAT;
	}
	FLAG_LIST
		.iter()
		.filter(|(name, _)| call.mentions(name))
		.fold(OFlags::empty(), |known, (_, flag)| known | *flag)
}
