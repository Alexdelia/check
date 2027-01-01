use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::environment_use::EnvironmentUse;
use crate::launcher_mark::marked_launcher_list;
use crate::package_folder::outside_variable;

#[derive(Clone, Copy)]
pub(crate) struct Comparison<'comparison> {
	pub directory: &'comparison Path,
	pub found_map: &'comparison BTreeMap<OsString, OsString>,
	pub planned_map: &'comparison BTreeMap<OsString, OsString>,
	pub used: EnvironmentUse<'comparison>,
}

impl Comparison<'_> {
	pub(crate) fn lacking(&self) -> Option<String> {
		self.leading_variable()
			.map(|variable| {
				format!("{variable} leads out of /nix/store, its packages are not compared")
			})
			.or_else(|| {
				self.used
					.launcher
					.outside(self.used.survey.has_joined())
					.or_else(|| self.project_launcher())
					.map(|name| {
						format!(
							"{name} keeps its environment elsewhere, its packages are not compared"
						)
					})
			})
			.or_else(|| {
				self.used.hidden_shim().map(|program| {
					format!(
						"{program} hides where its packages lie, they are not compared",
						program = program.display()
					)
				})
			})
	}

	fn leading_variable(&self) -> Option<String> {
		let name_list: Vec<String> = self
			.used
			.reach()
			.package_env()
			.iter()
			.filter(|name| {
				let found = self.found_map.get(OsStr::new(name));
				found.is_none() || found != self.planned_map.get(OsStr::new(name))
			})
			.cloned()
			.collect();
		outside_variable(&name_list, self.planned_map, self.used.store_folder)
	}

	fn project_launcher(&self) -> Option<&'static str> {
		if self.used.survey.has_joined() || !self.used.reach().is_own_command() {
			return None;
		}
		self.directory
			.ancestors()
			.take_while(|folder| folder.starts_with(self.used.root))
			.flat_map(marked_launcher_list)
			.find(|name| self.used.search.find(name).is_some())
	}
}
