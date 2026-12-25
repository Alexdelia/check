use std::fs;
use std::io;
use std::path::Path;

use crate::unit::{Unit, UnitPlace};
use crate::unit_key::UnitKey;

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
