use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use once::Key;

use crate::unit::{Unit, UnitPlace};
use crate::unit_key::UnitKey;

pub(crate) fn message_key(path: &Path, unit_key: &UnitKey) -> io::Result<Option<Key>> {
	match fs::read(path) {
		Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
		read => read.map(|content| Some(unit_key.message(&content))),
	}
}

pub(crate) fn message_unit<'unit>(
	path: &'unit Path,
	unit_key: &UnitKey,
) -> io::Result<Unit<'unit>> {
	let content = fs::read(path).map_err(|error| {
		io::Error::new(
			error.kind(),
			format!("{path}: {error}", path = path.display()),
		)
	})?;
	Ok(Unit {
		key: unit_key.message(&content),
		place: UnitPlace::Message(path),
	})
}
