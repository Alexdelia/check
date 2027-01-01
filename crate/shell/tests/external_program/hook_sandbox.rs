use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, Permissions};
use std::iter;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use capture::test_support::environment_program;
use capture::{Call, Capture as _, System};
use shell::{ShellEnv, ShellError, ShellOrigin, ShellRequest, build_env, cached_env};
use tempfile::TempDir;

const KEY: &str = "key";

const NIX: &str = r#"
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
while [ "$1" != --command ]; do
	[ "$1" = --profile ] && : >"$2"
	shift
done
shift
. ./hook.sh
exec "$@"
"#;

pub(crate) struct HookSandbox {
	folder: TempDir,
	real: PathBuf,
}

impl HookSandbox {
	pub(crate) fn add_root(&self, name: &str) -> PathBuf {
		let root = self.path(name);
		fs::create_dir_all(&root).unwrap();
		fs::write(root.join("flake.nix"), "{ }").unwrap();
		root
	}

	pub(crate) fn build(&self, root: &Path) -> Result<ShellEnv, ShellError> {
		let caller = |name: &str| match name {
			"HOME" => Some(self.real.clone().into_os_string()),
			"PATH" => env::join_paths(
				iter::once(self.path("bin")).chain(env::split_paths(&search_path())),
			)
			.ok(),
			_ => None,
		};
		self.with_request(root, |request| {
			build_env(&System, request, &caller, &|_| Some(String::from(KEY)))
		})
	}

	pub(crate) fn cached(&self, root: &Path) -> Option<ShellEnv> {
		self.with_request(root, cached_env)
	}

	pub(crate) fn forget(&self) {
		fs::remove_file(self.path("shell/key.json")).unwrap();
	}

	pub(crate) fn git(&self, directory: &Path, argument_list: &[&str]) {
		let call = Call::new("git", directory)
			.argument_list(["-c", "user.name=me", "-c", "user.email=me@example.org"])
			.argument_list(argument_list.iter().copied())
			.env_clear()
			.env("GIT_CONFIG_GLOBAL", "/dev/null")
			.env("GIT_CONFIG_NOSYSTEM", "1")
			.env("HOME", &self.real)
			.env("PATH", search_path());
		let captured = System.run(&call).unwrap();
		assert!(captured.passed(), "{text}", text = captured.error_text());
	}

	pub(crate) fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let sandbox = Self {
			real: fs::canonicalize(folder.path()).unwrap(),
			folder,
		};
		drop(environment_program(&sandbox.path("bin"), &search_path()).unwrap());
		sandbox.write_nix();
		sandbox
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.real.join(name)
	}

	fn with_request<T>(&self, root: &Path, run: impl Fn(&ShellRequest<'_>) -> T) -> T {
		run(&ShellRequest {
			built_after: None,
			directory: &self.folder.path().join("shell"),
			given_list: &[],
			key: KEY,
			origin: ShellOrigin::Flake(None),
			program: Some(&self.path("bin/environment-program")),
			root,
			temporary: &self.path("run"),
		})
	}

	fn write_nix(&self) {
		let bash = env::split_paths(&search_path())
			.map(|directory| directory.join("bash"))
			.find(|path| path.is_file())
			.unwrap();
		let program = self.path("bin/nix");
		fs::create_dir_all(self.path("bin")).unwrap();
		fs::write(
			&program,
			format!(
				"#!{bash}\nexport PATH='{path}'\n{NIX}",
				bash = bash.display(),
				path = search_path().to_str().unwrap()
			),
		)
		.unwrap();
		fs::set_permissions(program, Permissions::from_mode(0o755)).unwrap();
	}
}

fn search_path() -> OsString {
	env::var_os("PATH").unwrap()
}

pub(crate) fn value<'env>(env: &'env ShellEnv, name: &str) -> &'env Path {
	Path::new(&env.variable_map[OsStr::new(name)])
}

pub(crate) fn write_hook(root: &Path, text: &str) {
	fs::write(root.join("hook.sh"), text).unwrap();
}
