use std::ffi::OsStr;
use std::fs;

use tempfile::TempDir;
use workspace::ShellState;

use crate::interpreter::LostInterpreter::{self, File, Program};

fn lost(content: &[u8]) -> Option<LostInterpreter> {
	let folder = TempDir::new().unwrap();
	let program = folder.path().join("tool");
	fs::write(&program, content).unwrap();
	fs::write(folder.path().join("known"), "").unwrap();
	fs::write(folder.path().join("env"), "").unwrap();
	let place = folder.path().display().to_string();
	let text = String::from_utf8_lossy(content).replace("/here", &place);
	if text.contains(&place) {
		fs::write(&program, text).unwrap();
	}
	LostInterpreter::of(&program, Some(OsStr::new(&place)))
}

#[test]
fn first_line_that_names_a_lost_file_is_told() {
	for (content, shown) in [
		(b"#!/lost/python3 -u\nx\n".as_slice(), "/lost/python3"),
		(b"#! /lost/a\n", "/lost/a"),
		(b"#!/lost/sh\r\necho\r\n", "/lost/sh\\r"),
		(b"#!/lost/caf\xe9\n", "/lost/caf\\xe9"),
		(b"#!/lost/never-ends", "/lost/never-ends"),
	] {
		assert_eq!(lost(content), Some(File(shown.to_owned())), "{content:?}");
	}
}

#[test]
fn first_line_that_searches_a_lost_program_is_told() {
	for (content, shown) in [
		("#!/here/env python3\nx\n", "python3"),
		("#! /here/env  python3 \n", "python3"),
		("#!/here/env python3", "python3"),
		("#!/here/env -S python3 -u\n", "python3"),
		("#!/here/env -SA=1 python3 -u\n", "python3"),
		("#!/here/env --split-string=python3 -u\n", "python3"),
		("#!/here/env known -u\n", "known -u"),
		("#!/here/env known\r\n", "known\\r"),
	] {
		assert_eq!(
			lost(content.as_bytes()),
			Some(Program(shown.to_owned())),
			"{content:?}"
		);
	}
}

#[test]
fn program_that_can_start_is_not_told() {
	for content in [
		b"".as_slice(),
		b"\x7fELF\x02\x01",
		b"echo\n",
		b"#!\n",
		b"#!/\n",
		b"#!relative/tool\n",
		b"#!/here/known python3\n",
		b"#!/here/env\n",
		b"#!/here/env known\n",
		b"#!/here/env -S known -u\n",
		b"#!/here/env -S -i python3\n",
		b"#!/here/env -S 'python3'\n",
		b"#!/here/env ./python3\n",
	] {
		assert_eq!(lost(content), None, "{content:?}");
	}
}

#[test]
fn help_says_what_to_write_or_to_install() {
	let help = |lost: LostInterpreter| lost.help(&ShellState::None);

	assert_eq!(help(Program("lost-tool".to_owned())), "install lost-tool");
	assert_eq!(
		help(Program("python3 -u".to_owned())),
		"change the first line of the script: `#!/usr/bin/env -S python3 -u`"
	);
	assert_eq!(
		help(File("/lost/a".to_owned())),
		"change the first line of the script: `#!/usr/bin/env NAME` finds NAME on the PATH"
	);
	for lost in [File("/lost/a\\r".to_owned()), Program("a\\r".to_owned())] {
		assert_eq!(
			help(lost),
			"its first line ends with CR LF: save the script with LF line ends"
		);
	}
}
