use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;

use crate::project::Project;

const NAME: &[u8] = b"caf\xe9.txt";
const SETTING: &str = "\
[check.word]
command = [\"bash\", \"-c\", 'if grep -q bad \"$1\"; then echo \"$1:1: bad\"; exit 1; fi', \"word\", \"{file}\"]
file = [\"*.txt\"]
input = []
parser = { pattern = '^(?P<path>[^:]+):(?P<line>[0-9]+): (?P<message>.+)$' }
";

#[test]
fn verdict_of_a_name_that_is_no_text_is_stored() {
	let project = Project::new(&[("check.toml", SETTING)]);
	fs::write(project.root().join(OsStr::from_bytes(NAME)), "bad\n").expect("not written");
	let first = project.check(&["--full"]);
	assert_eq!(first.code, Some(1_i32), "{first:?}");
	assert!(!first.output.contains("cannot write"), "{first:?}");
	assert!(!first.error.contains("cannot write"), "{first:?}");
	let second = project.check(&["--full"]);
	assert_eq!(second.code, Some(1_i32), "{second:?}");
	assert!(second.output.contains("stored result"), "{second:?}");
	assert!(second.output.contains("caf\u{fffd}.txt:1"), "{second:?}");
}
