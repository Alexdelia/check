use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use capture::LocalFuture;
use once::{Key, KeyEncoder};

use crate::test_build::{build_env, build_failure};
use crate::test_end::{Halted, broken};
use crate::toolbox::{EnvMap, ToolCall, Toolbox};
use crate::workspace::Workspace;
use crate::{TestMemory, TestRequest};

const CONTENT_NAME_LIST: [&str; 4] = ["Cargo.lock", "Cargo.toml", "config", "config.toml"];
const DOMAIN: &str = "check-rust-workspace";
const MANIFEST_ARGUMENT: &str = "--manifest-path";
const NETWORK_ARGUMENT_LIST: [&str; 2] = ["--frozen", "--offline"];
const RUST_EXTENSION: &str = "rs";
const VERSION: u32 = 1;

pub(crate) fn read_workspace<'run>(
	toolbox: &'run Toolbox<'run>,
	memory: &'run dyn TestMemory,
) -> LocalFuture<'run, Halted<(Workspace, Option<Vec<u8>>)>> {
	Box::pin(async move {
		let name = memo_name(toolbox.request);
		if let Some(workspace) = memory
			.memo(&name)
			.and_then(|memo| serde_json::from_slice(&memo).ok())
		{
			return Ok((workspace, None));
		}
		let metadata = read_metadata(toolbox).await?;
		let workspace = Workspace::from_metadata(&metadata)
			.ok_or_else(|| broken("cannot read the output of cargo metadata", ""))?;
		if let Ok(memo) = serde_json::to_vec(&workspace) {
			let _: Option<()> = memory.set_memo(&name, &memo).ok();
		}
		Ok((workspace, Some(metadata)))
	})
}

pub(crate) fn read_metadata<'run>(
	toolbox: &'run Toolbox<'run>,
) -> LocalFuture<'run, Halted<Vec<u8>>> {
	Box::pin(async move {
		let captured = toolbox
			.run(ToolCall {
				argument_list: argument_list(toolbox.request),
				env: &EnvMap::new(),
				help: "",
				label: "metadata",
				line: None,
				program: OsStr::new("cargo"),
			})
			.await?;
		if captured.passed() {
			Ok(captured.stdout)
		} else {
			Err(build_failure(
				toolbox,
				&build_env(toolbox.request.slot, EnvMap::new()),
				"cargo metadata",
				&captured,
			)
			.await)
		}
	})
}

fn argument_list(request: &TestRequest<'_>) -> Vec<OsString> {
	let mut argument_list: Vec<OsString> = ["metadata", "--format-version", "1", "--locked"]
		.map(OsString::from)
		.to_vec();
	let mut is_manifest = false;
	for argument in request.argument_list {
		if is_manifest
			|| argument.starts_with(MANIFEST_ARGUMENT)
			|| NETWORK_ARGUMENT_LIST.contains(&argument.as_str())
		{
			argument_list.push(argument.into());
		}
		is_manifest = argument == MANIFEST_ARGUMENT;
	}
	argument_list
}

fn memo_name(request: &TestRequest<'_>) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	encoder.push_key(&request.identity);
	encoder.push_byte_list(request.root.as_os_str().as_bytes());
	for argument in request.argument_list {
		encoder.push_text(argument);
	}
	for (path, entry) in request.tree.iter() {
		let is_content = path
			.file_name()
			.is_some_and(|name| CONTENT_NAME_LIST.iter().any(|known| name == *known));
		if is_content || is_rust(path) {
			encoder.push_byte_list(path.as_os_str().as_bytes());
		}
		if is_content {
			encoder.push_byte_list(entry.id.as_bytes());
		}
	}
	encoder.key()
}

fn is_rust(path: &Path) -> bool {
	path.extension()
		.is_some_and(|extension| extension == RUST_EXTENSION)
}
