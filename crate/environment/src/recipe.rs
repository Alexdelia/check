use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::sync::Arc;

use crate::Place;
use crate::caller_base::CallerBase;
use crate::variable_layer::VariableLayer;

#[derive(Clone, Default, Eq, PartialEq)]
pub struct Recipe {
	caller: Arc<CallerBase>,
	layer: VariableLayer,
}

impl Recipe {
	pub(crate) const fn new(caller: Arc<CallerBase>, layer: VariableLayer) -> Self {
		Self { caller, layer }
	}

	pub(crate) fn variable_list(
		&self,
		place: &Place<'_>,
		is_linked: bool,
	) -> Vec<(OsString, OsString)> {
		self.layer
			.variable_map(place, is_linked)
			.into_iter()
			.collect()
	}

	pub(crate) fn withheld_list(&self, text: &str) -> Vec<String> {
		self.caller.withheld_list(&self.layer.planned_map(), text)
	}
}

impl Debug for Recipe {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Recipe")
			.field("name_list", &self.layer.planned_map().keys())
			.finish_non_exhaustive()
	}
}
