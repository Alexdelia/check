use std::ffi::OsString;
use std::iter;

use crate::TestRequest;
use crate::program_search::program_on_path;
use crate::target_runner::{NO_PROFILE, PROFILE_FILE_VARIABLE};
use crate::test_end::{Halted, broken};
use crate::toolbox::EnvMap;
use crate::workspace::Workspace;

pub(crate) const WRAPPER_CRATE_VARIABLE: &str = "__CARGO_LLVM_COV_RUSTC_WRAPPER_CRATE_NAMES";
pub(crate) const INSTRUMENTATION_FLAG: &str = "-C\x1finstrument-coverage\x1f--cfg=coverage";
const MARK_VARIABLE: &str = "CARGO_LLVM_COV";
const MISSING_WRAPPER: &str = "cannot start cargo-llvm-cov: it is not on PATH; it instruments the workspace crates, add it to the environment of the project";
const WRAPPER: &str = "cargo-llvm-cov";
const WRAPPER_FLAG_VARIABLE: &str = "__CARGO_LLVM_COV_RUSTC_WRAPPER_RUSTFLAGS";
const WRAPPER_MARK_VARIABLE: &str = "__CARGO_LLVM_COV_RUSTC_WRAPPER";

pub(crate) fn instrumented_env(request: &TestRequest<'_>, workspace: &Workspace) -> Halted<EnvMap> {
	let wrapper =
		program_on_path(request, WRAPPER).ok_or_else(|| broken(MISSING_WRAPPER, String::new()))?;
	let crate_name_list = workspace
		.crate_name_set
		.iter()
		.map(String::as_str)
		.collect::<Vec<_>>()
		.join(",");
	Ok([
		(MARK_VARIABLE, "1"),
		(PROFILE_FILE_VARIABLE, NO_PROFILE),
		(WRAPPER_CRATE_VARIABLE, &crate_name_list),
		(WRAPPER_FLAG_VARIABLE, INSTRUMENTATION_FLAG),
		(WRAPPER_MARK_VARIABLE, "1"),
	]
	.into_iter()
	.map(|(name, value)| (OsString::from(name), OsString::from(value)))
	.chain(iter::once((
		"RUSTC_WRAPPER".into(),
		wrapper.into_os_string(),
	)))
	.collect())
}
