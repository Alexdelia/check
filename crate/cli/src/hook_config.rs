use std::path::{Path, PathBuf};

use app::Exit;
use engine::HookDifference;
use hook::HookSetting;
use setting::FILE_NAME;
use ui::resource::{diagnostic, hinted_command};
use ui::{Prose, prose};
use workspace::{OpenError, OpenErrorKind, SettingFile, is_in_store};

use crate::failure::Failure;
use crate::process_host::ProcessHost;

const INSTALL: [&str; 3] = ["check", "hook", "install"];

#[derive(Debug, Default)]
pub(crate) struct HookedFile {
	pub path: Option<PathBuf>,
	pub warning: Option<Failure>,
}

#[derive(Clone, Debug)]
pub(crate) struct OtherFile {
	pub help: Prose,
	pub prose: Prose,
}

impl HookedFile {
	pub(crate) fn chosen(
		typed: Option<&Path>,
		host: &ProcessHost,
		known: HookSetting,
	) -> Result<Self, Failure> {
		let request = host.worktree_request(typed);
		if typed.is_none() && request.setting.variable.is_none() {
			return Ok(Self::kept(host, known));
		}
		let file = host.setting_file(&request)?;
		if is_in_store(&file.path) {
			return Err(in_store(&file.path));
		}
		Ok(Self {
			path: (!file.is_at_the_root()).then_some(file.path),
			warning: None,
		})
	}

	fn kept(host: &ProcessHost, known: HookSetting) -> Self {
		let path = known.given();
		Self {
			warning: unread(host, path.as_deref()),
			path,
		}
	}
}

pub(crate) fn unread_setting(host: &ProcessHost, known: &HookSetting) -> Option<Failure> {
	if *known == HookSetting::NotInstalled {
		return None;
	}
	unread(host, known.clone().given().as_deref())
}

fn replaced_by_the_root_file(path: &Path) -> Failure {
	Failure::new(
		Exit::Config,
		format!(
			"{path} is not here, the git hooks use {FILE_NAME}",
			path = path.display()
		),
	)
	.with_help(install_with(Path::new(FILE_NAME)))
}

fn read_by_the_hooks(host: &ProcessHost, given: Option<&Path>) -> Result<SettingFile, OpenError> {
	let mut request = host.worktree_request(given);
	request.setting.is_hook = true;
	request.setting.variable = None;
	host.setting_file(&request)
}

pub(crate) fn install_command(known: &HookSetting) -> Prose {
	match known {
		HookSetting::Default | HookSetting::NotInstalled => prose!("{}", hinted_command(&INSTALL)),
		HookSetting::Given(path) => install_with(path),
	}
}

pub(crate) fn other_file(host: &ProcessHost, known: HookSetting) -> Option<OtherFile> {
	let request = host.worktree_request(None);
	let used = host.setting_file(&request).ok()?;
	let place = host.place(&request.setting).ok()?;
	let difference = HookDifference::between(&place.root, known, &used)?;
	Some(OtherFile {
		help: install_with(&difference.used),
		prose: prose!("{}", diagnostic(None, None, &difference.to_string())),
	})
}

fn in_store(path: &Path) -> Failure {
	Failure::new(
		Exit::Config,
		format!(
			"{path} is in the nix store: its name changes with its text, the git hooks would keep the old one",
			path = path.display()
		),
	)
	.with_help(prose!("keep the settings in a file of the repository"))
}

fn install_with(path: &Path) -> Prose {
	let word = path.display().to_string();
	prose!(
		"{}",
		hinted_command(&[INSTALL.as_slice(), &["--config", &word]].concat())
	)
}

fn unread(host: &ProcessHost, given: Option<&Path>) -> Option<Failure> {
	match read_by_the_hooks(host, given) {
		Err(error) => (error.kind == OpenErrorKind::Setting).then(|| error.into()),
		Ok(file) => given
			.filter(|path| file.is_at_the_root() && *path != Path::new(FILE_NAME))
			.map(replaced_by_the_root_file),
	}
}
