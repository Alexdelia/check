use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use setting::Check;

use crate::caller_base::CallerBase;
use crate::caller_layer::CallerLayer;
use crate::check_reach::CheckReach;
use crate::comparison::Comparison;
use crate::config_part::ConfigPart;
use crate::environment_use::EnvironmentUse;
use crate::folder_label::folder_label;
use crate::hook_variable::hook_warning_list;
use crate::launcher::Launcher;
use crate::memo::Memo;
use crate::path_part::PathPart;
use crate::program_identity::ProgramIdentity;
use crate::program_need::ProgramNeed;
use crate::program_search::ProgramSearch;
use crate::python_library::user_library;
use crate::python_package::library_text;
use crate::shell_base::ShellBase;
use crate::snapshot_rule::SnapshotRule;
use crate::toolchain::Toolchain;
use crate::variable_layer::VariableLayer;
use crate::variable_name::is_reserved;
use crate::variable_part::variable_part_map;
use crate::{
	CheckEnvironment, EnvironmentSearch, EnvironmentSource, EnvironmentSurvey, FoundEnvironment,
	Recipe,
};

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
		let launcher = Launcher::of(self.check);
		let caller = CallerBase::shared(self.source.caller);
		let layer = CallerLayer {
			base: &caller,
			check: self.check,
			has_shell: self.source.shell.is_some(),
			launcher: &launcher,
			need: &need,
		};
		let directory = self.directory();
		let survey = self.survey(&directory, &launcher);
		let variable = self.variable_layer(&layer, &survey);
		let planned_map = variable.planned_map();
		let user_library = user_library(&planned_map);
		let search = self.search(&caller, &variable);
		let used = EnvironmentUse {
			check: self.check,
			launcher: &launcher,
			need: &need,
			root: self.source.root,
			search,
			store_folder: self.store_folder,
			survey: &survey,
			user_library: user_library.as_deref(),
		};
		let comparison = Comparison {
			directory: &directory,
			found_map: &variable.found_map,
			planned_map: &planned_map,
			used,
		};
		let mut environment = CheckEnvironment {
			guessed: self.guessed(&survey),
			package_part: used.package_part(),
			part_map: self.part_map(&variable, &layer, &planned_map),
			shared: used.shared(),
			uncompared: comparison.lacking(),
			warning_list: self.warning_list(&survey),
			..CheckEnvironment::default()
		};
		let package_map = environment.package_part.text_map(self.memo(), library_text);
		environment.part_map.extend(package_map);
		let identity = self.identity(search, &directory, &planned_map);
		self.add_program(&mut environment, &need, &identity)?;
		environment.recipe = Recipe::new(Arc::clone(&caller), variable);
		Ok(environment)
	}

	fn guessed(&self, survey: &EnvironmentSurvey) -> Option<String> {
		survey
			.guessed
			.as_ref()
			.filter(|_| self.reach().lives_in_environment())
			.map(|folder| folder_label(folder, self.source.root))
	}

	const fn identity<'identity>(
		&'identity self,
		search: ProgramSearch<'identity>,
		directory: &'identity Path,
		planned_map: &'identity BTreeMap<OsString, OsString>,
	) -> ProgramIdentity<'identity> {
		ProgramIdentity {
			memo: self.memo(),
			search,
			store_folder: self.store_folder,
			toolchain: Toolchain {
				capture: self.source.capture,
				directory,
				memo: self.memo(),
				variable_map: planned_map,
			},
		}
	}

	const fn memo(&self) -> Memo<'_> {
		Memo {
			now: self.source.now,
			store: self.source.store,
		}
	}

	fn part_map(
		&self,
		variable: &VariableLayer,
		layer: &CallerLayer<'_>,
		planned_map: &BTreeMap<OsString, OsString>,
	) -> BTreeMap<String, String> {
		let mut part_map = variable_part_map(variable, &layer.unset_list());
		let config = ConfigPart {
			check: self.check,
			need: layer.need,
			reads_freely: self.reach().searches_freely(),
			variable_map: planned_map,
		};
		part_map.extend(config.map());
		if self.reach().searches_freely() {
			let folder_list = [
				variable.found_folder_list.as_slice(),
				&variable.shell.env.path_list,
				&variable.caller_folder_list,
			]
			.concat();
			let path = PathPart::shared(
				&folder_list,
				self.source.now,
				self.source.root,
				self.store_folder,
			);
			drop(part_map.insert(PATH_PART.to_owned(), path.text.clone()));
		}
		part_map
	}

	const fn reach(&self) -> CheckReach<'_> {
		CheckReach { check: self.check }
	}

	fn search<'search>(
		&self,
		caller: &'search CallerBase,
		variable: &'search VariableLayer,
	) -> ProgramSearch<'search> {
		ProgramSearch {
			caller: &caller.folder_list,
			found: &variable.found_folder_list,
			shell: self
				.source
				.shell
				.map(|_| variable.shell.env.path_list.as_slice()),
		}
	}

	fn survey(&self, directory: &Path, launcher: &Launcher) -> EnvironmentSurvey {
		EnvironmentSearch {
			caller: self.source.caller,
			directory,
			has_shell: self.source.shell.is_some(),
			is_tracked: self.source.is_tracked,
			joins_the_active: launcher.joins_the_active(),
			root: self.source.root,
		}
		.survey()
	}

	fn variable_layer(&self, layer: &CallerLayer<'_>, survey: &EnvironmentSurvey) -> VariableLayer {
		let given = |found: &FoundEnvironment| found.variable_map.clone();
		VariableLayer {
			base_map: layer.base_map(),
			caller_folder_list: if self.source.shell.is_some() {
				Vec::new()
			} else {
				layer.base.folder_list.clone()
			},
			found_folder_list: survey
				.found_list
				.iter()
				.map(|found| found.program_folder.clone())
				.collect(),
			found_map: if self.reach().lives_in_environment() {
				survey.found_list.iter().flat_map(given).collect()
			} else {
				BTreeMap::new()
			},
			keyed_map: layer.keyed_map(),
			root: self.source.root.to_path_buf(),
			shell: self
				.source
				.shell
				.map_or_default(|shell| ShellBase::shared(shell, self.source.root)),
			snapshot: SnapshotRule {
				has_environment: survey.has_joined(),
				launcher: layer.launcher.clone(),
				searches_freely: self.reach().searches_freely(),
			},
			template_map: self
				.check
				.env_map
				.iter()
				.filter(|(name, _)| !is_reserved(OsStr::new(name)))
				.map(|(name, text)| (name.clone(), text.clone()))
				.collect(),
			user_map: layer.user_map(),
		}
	}

	fn warning_list(&self, survey: &EnvironmentSurvey) -> Vec<String> {
		let mut warning_list = hook_warning_list(self.check, self.source.caller);
		if self.reach().lives_in_environment() {
			warning_list.extend(survey.warning_list(self.source.root));
		}
		warning_list
	}
}
