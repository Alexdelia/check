use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::ContentHash;
use setting::{Check, Kind};
use shell::ShellEnv;

use crate::caller_layer::CallerLayer;
use crate::home_config::{cargo_part, home_part_map};
use crate::memo::Memo;
use crate::path_part::path_part;
use crate::program_identity::ProgramIdentity;
use crate::program_need::ProgramNeed;
use crate::program_search::ProgramSearch;
use crate::recipe::Recipe;
use crate::toolchain::Toolchain;
use crate::variable_name::{HOME, is_barred, is_reserved};
use crate::withheld::withheld_set;
use crate::{CheckEnvironment, EnvironmentSource};

const CARGO_CONFIG_PART: &str = "cargo home config.toml";
const PATH_PART: &str = "path";
const UNSET: &str = "unset";

#[derive(Clone, Copy)]
pub(crate) struct EnvironmentBuild<'build> {
	pub check: &'build Check,
	pub source: EnvironmentSource<'build>,
	pub store_folder: &'build Path,
}

impl EnvironmentBuild<'_> {
	pub(crate) fn environment(&self) -> io::Result<CheckEnvironment> {
		let Some(need) = ProgramNeed::of(self.check) else {
			return Ok(CheckEnvironment::default());
		};
		let layer = CallerLayer {
			caller: self.source.caller,
			check: self.check,
			has_shell: self.source.shell.is_some(),
			need: &need,
		};
		let caller_folder_list = self.source.caller.search_path();
		let recipe = self.recipe(&layer, &caller_folder_list);
		let planned_map = recipe.planned_map();
		let mut part_map = variable_part_map(&recipe, &layer);
		part_map.extend(home_part_map(self.home_config_list(), &planned_map));
		if need.uses_cargo() {
			drop(part_map.insert(CARGO_CONFIG_PART.to_owned(), cargo_part(&planned_map)));
		}
		if self.searches_freely() {
			let folder_list = [recipe.rooted.path_list.as_slice(), &recipe.caller_folder_list];
			let text = path_part(&folder_list.concat(), self.source.root, self.store_folder);
			drop(part_map.insert(PATH_PART.to_owned(), text));
		}
		let mut environment = CheckEnvironment {
			link_list: Vec::new(),
			missing_list: Vec::new(),
			part_map,
			withheld_set: withheld_set(self.source.caller, &planned_map),
			recipe,
		};
		self.add_program(&mut environment, &need, &caller_folder_list, &planned_map)?;
		Ok(environment)
	}

	fn add_program(
		&self,
		environment: &mut CheckEnvironment,
		need: &ProgramNeed,
		caller_folder_list: &[PathBuf],
		planned_map: &BTreeMap<OsString, OsString>,
	) -> io::Result<()> {
		let search = ProgramSearch {
			caller_folder_list,
			shell_folder_list: self
				.source
				.shell
				.map(|_| environment.recipe.rooted.path_list.as_slice()),
		};
		let directory = self.directory();
		let identity = self.identity(&directory, planned_map);
		for name in &need.name_list {
			let Some(program) = search.find(name) else {
				environment.missing_list.push(name.clone());
				continue;
			};
			let text = identity.text(&program.path)?;
			drop(environment.part_map.insert(format!("program {name}"), text));
			if program.is_linked {
				environment.link_list.push(program.path);
			}
		}
		Ok(())
	}

	fn directory(&self) -> PathBuf {
		let directory = self.source.root.join(&self.check.directory);
		if self.check.directory.as_os_str().is_empty() || !directory.is_dir() {
			self.source.root.to_path_buf()
		} else {
			directory
		}
	}

	fn home_config_list(&self) -> &[String] {
		match &self.check.kind {
			Kind::Command(command) => &command.home_config_list,
			Kind::Format(format) => &format.home_config_list,
			Kind::Policy(_) | Kind::Test(_) => &[],
		}
	}

	fn identity<'identity>(
		&'identity self,
		directory: &'identity Path,
		variable_map: &'identity BTreeMap<OsString, OsString>,
	) -> ProgramIdentity<'identity> {
		let memo = Memo {
			now: self.source.now,
			store: self.source.store,
		};
		ProgramIdentity {
			memo,
			store_folder: self.store_folder,
			toolchain: Toolchain {
				capture: self.source.capture,
				directory,
				memo,
				variable_map,
			},
		}
	}

	fn recipe(&self, layer: &CallerLayer<'_>, caller_folder_list: &[PathBuf]) -> Recipe {
		let mut rooted: ShellEnv = self.source.shell.cloned().unwrap_or_default();
		rooted.path_list.retain(|folder| folder.is_absolute());
		rooted
			.variable_map
			.retain(|name, _| name != HOME && !is_barred(name));
		rooted.variable_map.extend(layer.keyed_map());
		Recipe {
			base_map: layer.base_map(),
			caller_folder_list: if self.source.shell.is_some() {
				Vec::new()
			} else {
				caller_folder_list.to_vec()
			},
			root: self.source.root.to_path_buf(),
			rooted,
			template_map: self
				.check
				.env_map
				.iter()
				.filter(|(name, _)| !is_reserved(OsStr::new(name)))
				.map(|(name, text)| (name.clone(), text.clone()))
				.collect(),
		}
	}

	fn searches_freely(&self) -> bool {
		self.check.preset.is_none() || matches!(self.check.kind, Kind::Test(_))
	}
}

fn part_name(name: &OsStr) -> String {
	format!("environment {name}", name = name.display())
}

fn value_text(value: &OsStr) -> String {
	ContentHash::of(value.as_bytes()).to_string()
}

fn variable_part_map(recipe: &Recipe, layer: &CallerLayer<'_>) -> BTreeMap<String, String> {
	let keyed = recipe.keyed();
	let mut part_map: BTreeMap<String, String> = layer
		.unset_list()
		.into_iter()
		.map(|name| (part_name(OsStr::new(name)), UNSET.to_owned()))
		.collect();
	part_map.extend(
		keyed
			.variable_map
			.iter()
			.map(|(name, value)| (part_name(name), value_text(value))),
	);
	part_map.extend(
		recipe
			.template_map
			.iter()
			.map(|(name, text)| (part_name(OsStr::new(name)), value_text(OsStr::new(text)))),
	);
	part_map
}
