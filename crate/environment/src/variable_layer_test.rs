use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use setting::Check;

use crate::test_support::{Sandbox, command, preset_command};
use crate::variable_layer::VariableLayer;

fn own(pass_env_list: &[&str], env_list: &[(&str, &str)]) -> Check {
	Check {
		env_map: env_list
			.iter()
			.map(|&(name, value)| (name.to_owned(), value.to_owned()))
			.collect(),
		pass_env_list: pass_env_list
			.iter()
			.map(|name| (*name).to_owned())
			.collect(),
		..command(&["tool"])
	}
}

fn value<'map>(variable_map: &'map BTreeMap<OsString, OsString>, name: &str) -> &'map str {
	variable_map
		.get(OsStr::new(name))
		.map_or("absent", |value| value.to_str().unwrap())
}

#[test]
fn folder_found_twice_stands_once_in_the_search_path() {
	let layer = VariableLayer {
		caller_folder_list: ["/tool", "/usr/bin", "/found"].map(PathBuf::from).to_vec(),
		found_folder_list: vec!["/found".into()],
		..VariableLayer::default()
	};
	assert_eq!(value(&layer.planned_map(), "PATH"), "/found:/tool:/usr/bin");
}

#[test]
fn check_sees_the_built_environment_only() {
	let mut sandbox = Sandbox::new();
	for name in ["API_TOKEN", "DISPLAY", "PWD", "CARGO_BUILD_JOBS", "EDITOR"] {
		sandbox.set(name, "x");
	}
	sandbox.set("USER", "me");
	sandbox.set("TERM", "xterm");
	sandbox.set("LANG", "fr_FR.UTF-8");
	sandbox.set("SSL_CERT_FILE", "/no-cert-file.crt");
	let home = sandbox.path("home");
	let text = |name: &str| home.join(name).into_os_string().into_string().unwrap();
	let expected = [
		("CARGO_HOME", text(".cargo")),
		("CARGO_TERM_COLOR", "never".to_owned()),
		("CHECK", "1".to_owned()),
		("CHECK_HOOK", "1".to_owned()),
		("GIT_OPTIONAL_LOCKS", "0".to_owned()),
		("HOME", home.to_str().unwrap().to_owned()),
		("LANG", "C.UTF-8".to_owned()),
		("NO_COLOR", "1".to_owned()),
		(
			"PATH",
			sandbox.path("bin").into_os_string().into_string().unwrap(),
		),
		("RUSTUP_HOME", text(".rustup")),
		("TEMP", "/private/tmp".to_owned()),
		("TEMPDIR", "/private/tmp".to_owned()),
		("TERM", "dumb".to_owned()),
		("TMP", "/private/tmp".to_owned()),
		("TMPDIR", "/private/tmp".to_owned()),
		("USER", "me".to_owned()),
	]
	.map(|(name, given)| (OsString::from(name), OsString::from(given)));
	assert_eq!(
		sandbox.variable_map(&own(&[], &[])),
		BTreeMap::from(expected)
	);
}

#[test]
fn later_layer_wins() {
	let mut sandbox = Sandbox::new();
	sandbox.set("A", "caller");
	sandbox.set("B", "caller");
	sandbox.set("C", "caller");
	sandbox.shell_with(
		&[],
		&[
			("A", OsStr::new("shell")),
			("B", OsStr::new("shell")),
			("C", OsStr::new("shell")),
			("TERM", OsStr::new("shell")),
		],
	);
	let variable_map = sandbox.variable_map(&own(&["B", "C"], &[("C", "own")]));
	assert_eq!(value(&variable_map, "A"), "shell");
	assert_eq!(value(&variable_map, "B"), "caller");
	assert_eq!(value(&variable_map, "C"), "own");
	assert_eq!(value(&variable_map, "TERM"), "shell");
}

#[test]
fn some_names_never_reach_a_check() {
	let mut sandbox = Sandbox::new();
	let barred_list = [
		"CARGO_BUILD_JOBS",
		"CARGO_TARGET_DIR",
		"CHECK_WRAPPER_PATH",
		"GIT_DIR",
		"GIT_INDEX_FILE",
		"GIT_WORK_TREE",
	];
	for name in barred_list {
		sandbox.set(name, "/caller");
	}
	sandbox.set("TMPDIR", "/caller");
	let variable_list = barred_list.map(|name| (name, OsStr::new("/shell")));
	sandbox.shell_with(&[], &variable_list);
	let mut asked = barred_list.to_vec();
	asked.extend(["*", "PATH", "TMPDIR"]);
	let check = own(&asked, &[("CARGO_TARGET_DIR", "x"), ("PATH", "x")]);
	let variable_map = sandbox.variable_map(&check);
	let part_map = sandbox.environment(&check).part_map;
	for name in barred_list {
		assert_eq!(value(&variable_map, name), "absent");
		assert!(!part_map.contains_key(&format!("environment {name}")));
	}
	assert_eq!(value(&variable_map, "TMPDIR"), "/private/tmp");
	assert_eq!(value(&variable_map, "PATH"), "/private/link");
}

#[test]
fn compiler_variables_pass_only_without_a_shell() {
	let mut sandbox = Sandbox::new();
	sandbox.set("RUSTFLAGS", "");
	sandbox.set("NIX_CONFIG", "cores = 1");
	let check = own(&[], &[]);
	assert_eq!(value(&sandbox.variable_map(&check), "RUSTFLAGS"), "");
	assert_eq!(value(&sandbox.variable_map(&check), "NIX_CONFIG"), "absent");
	let nix = preset_command(&["nix"]);
	assert_eq!(
		value(&sandbox.variable_map(&nix), "NIX_CONFIG"),
		"cores = 1"
	);
	sandbox.shell_with(&[], &[]);
	assert_eq!(value(&sandbox.variable_map(&check), "RUSTFLAGS"), "absent");
	assert_eq!(
		value(&sandbox.variable_map(&nix), "NIX_CONFIG"),
		"cores = 1"
	);
}

#[test]
fn proxy_passes_to_network_and_nix_checks_only() {
	let mut sandbox = Sandbox::new();
	sandbox.set("https_proxy", "http://p");
	let network = Check {
		network: true,
		..own(&[], &[])
	};
	assert_eq!(
		value(&sandbox.variable_map(&network), "https_proxy"),
		"http://p"
	);
	assert_eq!(
		value(
			&sandbox.variable_map(&command(&["nix-build"])),
			"https_proxy"
		),
		"http://p"
	);
	assert_eq!(
		value(&sandbox.variable_map(&own(&[], &[])), "https_proxy"),
		"absent"
	);
	assert!(
		!sandbox
			.environment(&network)
			.part_map
			.contains_key("environment https_proxy")
	);
}

#[test]
fn root_and_temporary_folder_are_filled_where_the_check_runs() {
	let mut sandbox = Sandbox::new();
	let library = sandbox.root.join("lib");
	sandbox.set("OWN_PLACE", &library);
	sandbox.shell_with(
		&["work/one/bin", "shell"],
		&[("DX_DIR", library.as_os_str())],
	);
	let check = own(
		&["OWN_*"],
		&[("MIXED", "a={tmp}/x:{root}/y:{root}:{other}")],
	);
	let snapshot = Path::new("/run/snapshot");
	let variable_map = sandbox.variable_map_in(&check, snapshot);
	assert_eq!(value(&variable_map, "DX_DIR"), "/run/snapshot/lib");
	assert_eq!(value(&variable_map, "OWN_PLACE"), "/run/snapshot/lib");
	assert_eq!(
		value(&variable_map, "MIXED"),
		"a=/private/tmp/x:/run/snapshot/y:/run/snapshot:{other}"
	);
	assert_eq!(
		value(&variable_map, "PATH"),
		format!(
			"/run/snapshot/bin:{shell}",
			shell = sandbox.path("shell").display()
		)
	);
	assert_eq!(
		value(&sandbox.variable_map(&check), "DX_DIR"),
		library.to_str().unwrap()
	);
}

#[test]
fn asked_variable_that_is_not_set_is_told_apart_from_an_empty_one() {
	let mut sandbox = Sandbox::new();
	let check = own(&["OWN_URL", "OWN_*"], &[]);
	let part = |place: &Sandbox| place.part(&check, "environment OWN_URL");
	assert_eq!(part(&sandbox), "unset");
	sandbox.set("OWN_URL", "");
	let empty = part(&sandbox);
	assert_ne!(empty, "unset");
	drop(sandbox.caller.variable_map.remove(OsStr::new("OWN_URL")));
	sandbox.shell_with(&[], &[("OWN_URL", OsStr::new(""))]);
	assert_eq!(part(&sandbox), empty);
}

#[test]
fn cargo_home_of_the_caller_is_made_absolute() {
	let mut sandbox = Sandbox::new();
	sandbox.set("CARGO_HOME", "cargo");
	sandbox.set("RUSTUP_HOME", "");
	let variable_map = sandbox.variable_map(&own(&[], &[]));
	assert_eq!(
		Path::new(value(&variable_map, "CARGO_HOME")),
		sandbox.path("work/one/cargo")
	);
	assert_eq!(
		Path::new(value(&variable_map, "RUSTUP_HOME")),
		sandbox.path("home/.rustup")
	);
}

#[test]
fn value_that_is_not_text_arrives_whole() {
	let mut sandbox = Sandbox::new();
	let odd = OsStr::from_bytes(b"\xff\xfe/x");
	sandbox.set("OWN_ODD", odd);
	assert_eq!(
		sandbox.variable_map(&own(&["OWN_ODD"], &[]))[OsStr::new("OWN_ODD")],
		odd
	);
}
