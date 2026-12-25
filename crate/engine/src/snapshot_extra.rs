use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use capture::{Call, Capture, Captured};

const GIT_VARIABLE_LIST: [&str; 6] = [
	"GIT_COMMON_DIR",
	"GIT_DIR",
	"GIT_INDEX_FILE",
	"GIT_NAMESPACE",
	"GIT_PREFIX",
	"GIT_WORK_TREE",
];
const INDEX_VARIABLE: &str = "GIT_INDEX_FILE";

pub(crate) struct SnapshotExtra {
	pub capture: &'static dyn Capture,
	pub common_dir: PathBuf,
	pub index: PathBuf,
	pub root: PathBuf,
	pub tree: String,
}

impl SnapshotExtra {
	fn answer(&self, argument_list: &[&str]) -> io::Result<Captured> {
		let place = |option: &str, value: &OsStr| -> OsString {
			[OsStr::new(option), value].into_iter().collect()
		};
		let call = GIT_VARIABLE_LIST
			.iter()
			.fold(Call::new("git", &self.root), |call, name| {
				call.env_remove(name)
			})
			.argument(place("--git-dir=", self.common_dir.as_os_str()))
			.argument(place("--work-tree=", self.root.as_os_str()))
			.argument_list(argument_list.iter().copied())
			.env(INDEX_VARIABLE, &self.index);
		let captured = self.capture.run(&call)?;
		if captured.passed() {
			Ok(captured)
		} else {
			Err(io::Error::other(
				String::from_utf8_lossy(&captured.stderr).trim().to_owned(),
			))
		}
	}

	pub(crate) fn path_list(&self) -> io::Result<Vec<PathBuf>> {
		drop(self.answer(&["read-tree", &self.tree])?);
		let listed = self.answer(&["ls-files", "--others", "--exclude-standard", "-z"])?;
		Ok(listed
			.stdout
			.split(|byte| *byte == 0)
			.filter(|name| !name.is_empty())
			.map(|name| PathBuf::from(OsStr::from_bytes(name)))
			.collect())
	}
}
