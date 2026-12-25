use std::fs;
use std::io;
use std::path::Path;
use std::time::SystemTime;

const START_MARK: &str = "start";

pub(crate) fn start_time(scratch: &Path) -> io::Result<SystemTime> {
	let mark = scratch.join(START_MARK);
	fs::write(&mark, [])?;
	fs::metadata(mark)?.modified()
}
