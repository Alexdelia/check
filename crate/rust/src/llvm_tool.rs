use std::path::{Path, PathBuf};

use crate::TestRequest;
use crate::program_search::program_on_path;
use crate::test_end::{Halted, broken};

pub(crate) const TOOL_HELP: &str =
	"; add the llvm-tools component to the toolchain, or set LLVM_COV and LLVM_PROFDATA";
const TOOL_DIRECTORY: &str = "bin";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LlvmTool {
	pub cov: PathBuf,
	pub profdata: PathBuf,
}

impl LlvmTool {
	pub(crate) fn find(
		request: &TestRequest<'_>,
		library_directory: Option<&Path>,
	) -> Halted<Self> {
		let found = |name, variable| {
			located(request, library_directory, name, variable)
				.ok_or_else(|| broken(format!("cannot find {name}{TOOL_HELP}"), ""))
		};
		Ok(Self {
			cov: found("llvm-cov", "LLVM_COV")?,
			profdata: found("llvm-profdata", "LLVM_PROFDATA")?,
		})
	}
}

fn located(
	request: &TestRequest<'_>,
	library_directory: Option<&Path>,
	name: &str,
	variable: &str,
) -> Option<PathBuf> {
	if let Some(path) = request.variable(variable) {
		return Some(PathBuf::from(path));
	}
	library_directory
		.and_then(Path::parent)
		.map(|directory| directory.join(TOOL_DIRECTORY).join(name))
		.filter(|path| path.is_file())
		.or_else(|| program_on_path(request, name))
}
