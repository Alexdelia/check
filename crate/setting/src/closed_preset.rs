use crate::{Check, Kind, PresetRead, preset};

#[must_use]
pub fn is_closed(check: &Check) -> bool {
	matches!(check.kind, Kind::Policy(_))
		|| check
			.preset
			.as_deref()
			.and_then(preset)
			.is_some_and(|found| found.read == PresetRead::OwnFile)
}
