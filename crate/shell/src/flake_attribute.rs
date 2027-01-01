use std::env::consts::ARCH;
use std::path::Path;

use crate::ShellError;

const ABSENCE: &str = "does not provide attribute";
const DEFAULT: &str = "default";
const NIX_FILE: &str = "shell.nix";
const PATH_SEPARATOR: char = '.';

pub(crate) fn flake_attribute(attribute: Option<&str>, is_old_name: bool) -> String {
	let system = system();
	match attribute {
		Some(path) if path.contains(PATH_SEPARATOR) => path.to_owned(),
		None if is_old_name => format!("devShell.{system}"),
		_ => format!(
			"devShells.{system}.{name}",
			name = attribute.unwrap_or(DEFAULT)
		),
	}
}

pub(crate) fn is_not_in_flake(message: &str, attribute: &str) -> bool {
	message.contains(ABSENCE) && message.contains(&format!("'{attribute}'"))
}

pub(crate) fn absent_shell_error(attribute: Option<&str>, root: &Path) -> ShellError {
	if let Some(name) = attribute {
		return ShellError::new(&format!("flake.nix has no dev shell '{name}'"))
			.with_help("nix flake show");
	}
	let help = if root.join(NIX_FILE).exists() {
		"[shell] nix = \"shell.nix\" in check.toml".to_owned()
	} else {
		format!(
			"write {wanted} in flake.nix, or take [shell] out of check.toml",
			wanted = flake_attribute(None, false)
		)
	};
	ShellError::new("flake.nix has no dev shell").with_help(&help)
}

fn system() -> String {
	let processor = if ARCH == "x86" { "i686" } else { ARCH };
	format!("{processor}-linux")
}
