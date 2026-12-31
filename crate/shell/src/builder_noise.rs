use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};

use crate::git_setting::is_git_setting;

const OUTPUT_LIST: &str = "outputs";

const SESSION_LIST: [&str; 15] = [
	"HOME",
	"LOGNAME",
	"OLDPWD",
	"PROMPT_COMMAND",
	"PS1",
	"PWD",
	"SHELL",
	"SHLVL",
	"TEMP",
	"TEMPDIR",
	"TERM",
	"TMP",
	"TMPDIR",
	"USER",
	"_",
];

const BUILDER_LIST: [&str; 73] = [
	"HOST_PATH",
	"NIX_ATTRS_JSON_FILE",
	"NIX_ATTRS_SH_FILE",
	"NIX_BUILD_CORES",
	"NIX_BUILD_TOP",
	"NIX_ENFORCE_PURITY",
	"NIX_GCROOT",
	"NIX_LOG_FD",
	"XDG_DATA_DIRS",
	"__darwinAllowLocalNetworking",
	"__ignoreNulls",
	"__impureHostDeps",
	"__propagatedImpureHostDeps",
	"__propagatedSandboxProfile",
	"__sandboxProfile",
	"__structuredAttrs",
	"allowSubstitutes",
	"allowedReferences",
	"allowedRequisites",
	"args",
	"buildCommand",
	"buildCommandPath",
	"buildInputs",
	"builder",
	"checkInputs",
	"cmakeFlags",
	"configureFlags",
	"depsBuildBuild",
	"depsBuildBuildPropagated",
	"depsBuildTarget",
	"depsBuildTargetPropagated",
	"depsHostHost",
	"depsHostHostPropagated",
	"depsTargetTarget",
	"depsTargetTargetPropagated",
	"disallowedReferences",
	"disallowedRequisites",
	"enableParallelBuilding",
	"enableParallelChecking",
	"enableParallelInstalling",
	"hardeningDisable",
	"impureEnvVars",
	"initialPath",
	"inputDerivation",
	"installCheckInputs",
	"makeFlags",
	"mesonFlags",
	"name",
	"nativeBuildInputs",
	"nativeCheckInputs",
	"nativeInstallCheckInputs",
	"ninjaFlags",
	"out",
	"outputHash",
	"outputHashAlgo",
	"outputHashMode",
	"outputs",
	"passAsFile",
	"patches",
	"pname",
	"preferLocalBuild",
	"propagatedBuildInputs",
	"propagatedNativeBuildInputs",
	"requiredSystemFeatures",
	"separateDebugInfo",
	"shell",
	"src",
	"srcs",
	"stdenv",
	"strictDeps",
	"system",
	"userHook",
	"version",
];

const HOOK_AND_PHASE_LIST: [&str; 34] = [
	"buildPhase",
	"checkPhase",
	"configurePhase",
	"distPhase",
	"fixupPhase",
	"installCheckPhase",
	"installPhase",
	"patchPhase",
	"phases",
	"postBuild",
	"postCheck",
	"postConfigure",
	"postFixup",
	"postHook",
	"postInstall",
	"postInstallCheck",
	"postPatch",
	"postPhases",
	"postShellHook",
	"postUnpack",
	"preBuild",
	"preCheck",
	"preConfigure",
	"preFixup",
	"preHook",
	"preInstall",
	"preInstallCheck",
	"prePatch",
	"prePhases",
	"preShellHook",
	"preUnpack",
	"shellHook",
	"sourceRoot",
	"unpackPhase",
];

const SWITCH_PREFIX_LIST: [&str; 2] = ["do", "dont"];

pub(crate) fn is_builder_noise(name: &OsStr) -> bool {
	is_session_noise(name)
		|| name.to_str().is_some_and(|text| {
			BUILDER_LIST.contains(&text)
				|| HOOK_AND_PHASE_LIST.contains(&text)
				|| is_builder_switch(text)
		})
}

pub(crate) fn is_session_noise(name: &OsStr) -> bool {
	name.to_str()
		.is_some_and(|text| SESSION_LIST.contains(&text) || is_git_setting(text))
}

pub(crate) fn output_name_list(env: &BTreeMap<OsString, OsString>) -> Vec<&OsStr> {
	env.get(OsStr::new(OUTPUT_LIST))
		.and_then(|output_list| output_list.to_str())
		.into_iter()
		.flat_map(str::split_ascii_whitespace)
		.map(OsStr::new)
		.collect()
}

fn is_builder_switch(name: &str) -> bool {
	SWITCH_PREFIX_LIST
		.iter()
		.filter_map(|prefix| name.strip_prefix(prefix))
		.any(|subject| subject.starts_with(|first: char| first.is_ascii_uppercase()))
}
