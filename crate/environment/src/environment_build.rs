use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use setting::{Check, Kind};

use crate::caller_base::CallerBase;
use crate::caller_layer::CallerLayer;
use crate::home_config::{cargo_part, home_part_map};
use crate::memo::Memo;
use crate::nix_config::nix_part;
use crate::package_folder::outside_variable;
use crate::path_part::PathPart;
use crate::program_identity::ProgramIdentity;
use crate::program_need::ProgramNeed;
use crate::program_search::ProgramSearch;
use crate::shell_base::ShellBase;
use crate::toolchain::Toolchain;
use crate::variable_layer::VariableLayer;
use crate::variable_name::is_reserved;
use crate::variable_part::variable_part_map;
use crate::{CheckEnvironment, EnvironmentSource, Recipe};

const CARGO_CONFIG_PART: &str = "cargo home config.toml";
const GIT_CONFIG_LIST: [&str; 2] = ["$XDG_CONFIG_HOME/git/config", ".gitconfig"];
const NIX_CONFIG_PART: &str = "nix config";
const PATH_PART: &str = "path";

#[derive(Clone, Copy)]
pub(crate) struct EnvironmentBuild<'build> {
	pub check: &'build Check,
	pub source: EnvironmentSource<'build>,
	pub store_folder: &'build Path,
}

impl EnvironmentBuild<'_> {
	fn add_program(
		&self,
		environment: &mut CheckEnvironment,
		need: &ProgramNeed,
		identity: &ProgramIdentity<'_>,
	) -> io::Result<()> {
		for name in need.name_list.iter().chain(&need.optional_name_list) {
			let Some(program) = identity.search.find(name) else {
				if need.name_list.contains(name) {
					environment.missing_list.push(name.clone());
				}
				continue;
			};
			let text = identity.text(&program.path)?;
			drop(environment.part_map.insert(format!("program {name}"), text));
			if let Ok(inside) = program.path.strip_prefix(self.source.root) {
				environment.project_program_list.push(inside.to_path_buf());
			}
			if program.is_linked {
				environment.link_list.push(program.path);
			}
		}
		Ok(())
	}

	fn config_part_map(
		&self,
		need: &ProgramNeed,
		layer: &CallerLayer<'_>,
		planned_map: &BTreeMap<OsString, OsString>,
	) -> BTreeMap<String, String> {
		let git_list = if layer.own_home().is_some() {
			GIT_CONFIG_LIST.as_slice()
		} else {
			&[]
		};
		let entry_list = self
			.home_config_list()
			.iter()
			.map(String::as_str)
			.chain(git_list.iter().copied());
		let mut part_map = home_part_map(entry_list, planned_map);
		if need.uses_cargo() || self.searches_freely() {
			drop(part_map.insert(CARGO_CONFIG_PART.to_owned(), cargo_part(planned_map)));
		}
		if need.uses_nix() {
			drop(part_map.insert(NIX_CONFIG_PART.to_owned(), nix_part(planned_map)));
		}
		part_map
	}

	fn directory(&self) -> PathBuf {
		let directory = self.source.root.join(&self.check.directory);
		if self.check.directory.as_os_str().is_empty() || !directory.is_dir() {
			self.source.root.to_path_buf()
		} else {
			directory
		}
	}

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
		let caller = CallerBase::shared(self.source.caller);
		let variable = self.variable_layer(&layer, &caller.folder_list);
		let planned_map = variable.planned_map();
		let mut part_map = variable_part_map(&variable, &layer.unset_list());
		part_map.extend(self.config_part_map(&need, &layer, &planned_map));
		let shell_folder_list = variable.shell.env.path_list.clone();
		if self.searches_freely() {
			let folder_list = [shell_folder_list.as_slice(), &variable.caller_folder_list].concat();
			let path = PathPart::shared(
				&folder_list,
				self.source.now,
				self.source.root,
				self.store_folder,
			);
			drop(part_map.insert(PATH_PART.to_owned(), path.text.clone()));
		}
		let mut environment = CheckEnvironment {
			package_variable: outside_variable(self.package_env(), &planned_map, self.store_folder),
			part_map,
			recipe: Recipe::new(Arc::clone(&caller), variable),
			..CheckEnvironment::default()
		};
		let search = ProgramSearch {
			caller_folder_list: &caller.folder_list,
			shell_folder_list: self.source.shell.map(|_| shell_folder_list.as_slice()),
		};
		let directory = self.directory();
		let identity = self.identity(search, &directory, &planned_map);
		self.add_program(&mut environment, &need, &identity)?;
		Ok(environment)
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
		search: ProgramSearch<'identity>,
		directory: &'identity Path,
		variable_map: &'identity BTreeMap<OsString, OsString>,
	) -> ProgramIdentity<'identity> {
		let memo = Memo {
			now: self.source.now,
			store: self.source.store,
		};
		ProgramIdentity {
			memo,
			search,
			store_folder: self.store_folder,
			toolchain: Toolchain {
				capture: self.source.capture,
				directory,
				memo,
				variable_map,
			},
		}
	}

	fn package_env(&self) -> &[String] {
		match &self.check.kind {
			Kind::Command(command) => &command.package_env,
			Kind::Format(_) | Kind::Policy(_) | Kind::Test(_) => &[],
		}
	}

	const fn searches_freely(&self) -> bool {
		self.check.preset.is_none()
			|| match &self.check.kind {
				Kind::Command(command) => command.compiles,
				Kind::Format(_) | Kind::Policy(_) => false,
				Kind::Test(_) => true,
			}
	}

	fn variable_layer(
		&self,
		layer: &CallerLayer<'_>,
		caller_folder_list: &[PathBuf],
	) -> VariableLayer {
		VariableLayer {
			base_map: layer.base_map(),
			caller_folder_list: if self.source.shell.is_some() {
				Vec::new()
			} else {
				caller_folder_list.to_vec()
			},
			keyed_map: layer.keyed_map(),
			root: self.source.root.to_path_buf(),
			shell: self
				.source
				.shell
				.map_or_default(|shell| ShellBase::shared(shell, self.source.root)),
			template_map: self
				.check
				.env_map
				.iter()
				.filter(|(name, _)| !is_reserved(OsStr::new(name)))
				.map(|(name, text)| (name.clone(), text.clone()))
				.collect(),
		}
	}
}
