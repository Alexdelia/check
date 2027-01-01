use std::collections::BTreeMap;

use crate::Access;
use crate::state::{Fingerprint, State};
use crate::used_name::UsedName;

pub(crate) fn without_the_inside_of_nothing(
	input_map: BTreeMap<UsedName, Fingerprint>,
) -> BTreeMap<UsedName, Fingerprint> {
	let mut nothing: Option<UsedName> = None;
	input_map
		.into_iter()
		.filter(|(name, fingerprint)| {
			let is_inside = nothing
				.as_ref()
				.is_some_and(|above| name.kind == above.kind && name.path.starts_with(&above.path));
			if !is_inside && *fingerprint == Fingerprint::new(Access::Absent, State::Absent) {
				nothing = Some(name.clone());
			}
			!is_inside || fingerprint.state != State::Absent
		})
		.collect()
}
