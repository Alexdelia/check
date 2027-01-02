use std::fs;
use std::io;

use crate::basis::JudgedMessage;
use crate::unit::{Unit, UnitPlace};
use crate::unit_key::UnitKey;

pub(crate) fn message_unit<'unit>(
	message: &'unit JudgedMessage,
	unit_key: &UnitKey,
) -> io::Result<Unit<'unit>> {
	let path = message.path.as_path();
	let content = fs::read(path).map_err(|error| {
		io::Error::new(
			error.kind(),
			format!("{path}: {error}", path = path.display()),
		)
	})?;
	Ok(Unit {
		key: unit_key.message(&content, &message.state),
		place: UnitPlace::Message(path),
	})
}
