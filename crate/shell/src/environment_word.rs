use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use capture::{Call, replaced_into};

pub(crate) const ENVIRONMENT_WORD: &str = "_environment";
pub(crate) const NOT_WRITTEN_EXIT: u8 = 74;

const HERE: &str = ".";
const NOT_STARTED_EXIT: u8 = 127;
pub(crate) const PRIVATE_FILE_MODE: u32 = 0o600;

#[must_use]
pub fn environment_word<VariableList>(
	argument_list: &[OsString],
	variable_list: VariableList,
) -> Option<u8>
where
	VariableList: Iterator<Item = (OsString, OsString)>,
{
	let [_, word, rest @ ..] = argument_list else {
		return None;
	};
	if word != ENVIRONMENT_WORD {
		return None;
	}
	match rest {
		[file] => Some(if written(Path::new(file), variable_list).is_ok() {
			0
		} else {
			NOT_WRITTEN_EXIT
		}),
		[output, error, program, given @ ..] => {
			let call = Call::new(program, HERE).argument_list(given);
			let refused = started(Path::new(output), Path::new(error), &call);
			let _: Option<()> = told(Path::new(error), Path::new(program), &refused).ok();
			Some(NOT_STARTED_EXIT)
		}
		_ => None,
	}
}

fn created(path: &Path) -> io::Result<File> {
	File::options()
		.create(true)
		.mode(PRIVATE_FILE_MODE)
		.truncate(true)
		.write(true)
		.open(path)
}

fn started(output: &Path, error: &Path, call: &Call) -> io::Error {
	match (created(output), created(error)) {
		(Ok(stdout), Ok(stderr)) => replaced_into(call, stdout, stderr),
		(Err(refused), _) | (_, Err(refused)) => refused,
	}
}

fn told(file: &Path, program: &Path, refused: &io::Error) -> io::Result<()> {
	let text = format!("error: {program}: {refused}\n", program = program.display());
	File::options()
		.append(true)
		.open(file)?
		.write_all(text.as_bytes())
}

fn written<VariableList>(path: &Path, variable_list: VariableList) -> io::Result<()>
where
	VariableList: Iterator<Item = (OsString, OsString)>,
{
	let mut text = Vec::new();
	for (name, value) in variable_list {
		text.extend_from_slice(name.as_bytes());
		text.push(b'=');
		text.extend_from_slice(value.as_bytes());
		text.push(0);
	}
	let mut file = File::options().write(true).open(path)?;
	fs::remove_file(path)?;
	file.write_all(&text)
}
