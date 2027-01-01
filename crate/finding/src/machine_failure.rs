use std::sync::LazyLock;

use crate::matcher::Matcher;
use crate::{Finding, Severity};

static MESSAGE: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(concat!(
		r"(?i)^failed to run custom build command|\block file\b.*--(?:frozen|locked)",
		r"|can't find crate for `(?:alloc|core|proc_macro|std|test)`",
		r"|compiled by an incompatible version of rustc|expected target triple",
		r"|^linking with `|^linker `|undefined reference to|cannot find -l",
		r"|file not found$|: no such file or directory|command not found",
		r"|no space left on device|cannot allocate memory|out of memory|too many open files",
		r"|permission denied|read-only file system|input/output error",
		r"|cannot find module|could not find a declaration file for module",
		r"|no module named|library stubs? (?:for|not installed)|could not be resolved",
		r"|unable to (?:import|resolve path to module)|target of uri doesn't exist",
		r"|no required module provides package|cannot find package|is not in std\b",
	))
});

pub(crate) fn is_machine_failure(finding: &Finding) -> bool {
	finding.severity == Severity::Error
		&& (finding.is_machine || MESSAGE.capture(&finding.message).is_some())
}
