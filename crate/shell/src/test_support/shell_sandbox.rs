use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process;

use capture::Capture;
use tempfile::TempDir;

use crate::git_folder::GitFolder;
use crate::known_path::known_path_list;
use crate::shell_build::ShellBuild;
use crate::stored_env::StoredEnv;
use crate::test_support::FakeNix;
use crate::{ShellEnv, ShellError, ShellOrigin, ShellRequest};

pub(crate) const PROGRAM: &str = "/bin/check";

pub(crate) struct ShellSandbox {
	directory: PathBuf,
	folder: TempDir,
	origin: ShellOrigin<'static>,
	root: PathBuf,
	store: PathBuf,
	temporary: PathBuf,
}

impl ShellSandbox {
	pub(crate) fn add_linked_root(&self, name: &str) -> PathBuf {
		let root = self.add_root(name);
		let own = self.root.join(".git/worktrees").join(name);
		fs::create_dir_all(&own).unwrap();
		fs::write(own.join("commondir"), "../..\n").unwrap();
		fs::write(
			root.join(".git"),
			format!("gitdir: {own}\n", own = own.display()),
		)
		.unwrap();
		root
	}

	pub(crate) fn add_profile(&self, key: &str) {
		let generation = format!("{key}.profile-7-link");
		symlink("/nix/store/gone", self.directory.join(&generation)).unwrap();
		symlink(&generation, self.directory.join(format!("{key}.profile"))).unwrap();
	}

	pub(crate) fn add_root(&self, name: &str) -> PathBuf {
		let root = self.folder.path().join(name);
		fs::create_dir_all(&root).unwrap();
		fs::write(root.join("flake.nix"), "{ }").unwrap();
		root
	}

	pub(crate) fn add_store_path(&self, name: &str) -> PathBuf {
		let path = self.store.join(name);
		fs::create_dir_all(&path).unwrap();
		path
	}

	pub(crate) fn build(
		&self,
		capture: &dyn Capture,
		request: &ShellRequest<'_>,
	) -> Result<ShellEnv, ShellError> {
		self.build_for(capture, request, &|name| self.caller(name))
	}

	pub(crate) fn build_for(
		&self,
		capture: &dyn Capture,
		request: &ShellRequest<'_>,
		caller: &dyn Fn(&str) -> Option<OsString>,
	) -> Result<ShellEnv, ShellError> {
		ShellBuild {
			caller,
			capture,
			current_key: &|_| Some(request.key.to_owned()),
			request,
			store: &self.store,
		}
		.env()
	}

	pub(crate) fn caller(&self, name: &str) -> Option<OsString> {
		match name {
			"HOME" => Some("/home/me".into()),
			"LANG" => Some("C.UTF-8".into()),
			"PATH" => Some(self.program_folder().into_os_string()),
			_ => None,
		}
	}

	pub(crate) fn directory(&self) -> &Path {
		&self.directory
	}

	pub(crate) fn name_list(&self) -> Vec<String> {
		let mut name_list: Vec<String> = fs::read_dir(&self.directory)
			.unwrap()
			.map(|entry| entry.unwrap().file_name().into_string().unwrap())
			.collect();
		name_list.sort();
		name_list
	}

	pub(crate) fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let real = fs::canonicalize(folder.path()).unwrap();
		let sandbox = Self {
			origin: ShellOrigin::Flake(None),
			directory: real.join("shell"),
			folder,
			root: real.join("repo"),
			store: real.join("store"),
			temporary: real.join("run"),
		};
		drop(sandbox.add_root("repo"));
		fs::create_dir_all(&sandbox.store).unwrap();
		fs::create_dir_all(sandbox.program_folder()).unwrap();
		for program in ["git", "nix"] {
			fs::write(sandbox.program_folder().join(program), "").unwrap();
		}
		sandbox
	}

	pub(crate) fn nix(&self, variable_list: &[&str]) -> FakeNix<'static> {
		let folder_list = [
			("BIN", self.program_folder()),
			("ROOT", self.root.clone()),
			("STORE", self.store.clone()),
			("WORK", self.work()),
		];
		let text = variable_list
			.iter()
			.map(|variable| {
				folder_list
					.iter()
					.fold(format!("{variable}\0"), |filled, (name, folder)| {
						filled.replace(name, folder.to_str().unwrap())
					})
			})
			.collect::<String>();
		FakeNix::printing(Some(text))
	}

	pub(crate) fn program_folder(&self) -> PathBuf {
		self.directory.with_file_name("bin")
	}

	pub(crate) fn request<'request>(&'request self, key: &'request str) -> ShellRequest<'request> {
		ShellRequest {
			built_after: None,
			directory: &self.directory,
			given_list: &[],
			key,
			origin: self.origin,
			program: Some(Path::new(PROGRAM)),
			root: &self.root,
			temporary: &self.temporary,
		}
	}

	pub(crate) fn root(&self) -> &Path {
		&self.root
	}

	pub(crate) const fn set_attribute(&mut self, attribute: Option<&'static str>) {
		self.origin = ShellOrigin::Flake(attribute);
	}

	pub(crate) const fn set_origin(&mut self, origin: ShellOrigin<'static>) {
		self.origin = origin;
	}

	pub(crate) fn store(&self) -> &Path {
		&self.store
	}

	pub(crate) fn temporary(&self) -> &Path {
		&self.temporary
	}

	pub(crate) fn work(&self) -> PathBuf {
		self.directory
			.join("key.tmp")
			.join(process::id().to_string())
	}

	pub(crate) fn write(&self, env: &ShellEnv, request: &ShellRequest<'_>) {
		let git = GitFolder::of(request.root);
		let known_list = known_path_list(request.root, &git, &[], &[]);
		fs::create_dir_all(&self.directory).unwrap();
		StoredEnv::of(env, request, &git, &known_list, &self.store)
			.write(request)
			.unwrap();
	}
}
