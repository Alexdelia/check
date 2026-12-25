use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use crate::ShellPlace;
use crate::shell_place::innermost_place;
use crate::test_support::ShellSandbox;

const TRACE: &str = "error:
       \u{2026} while calling the 'import' builtin
         at ROOT/flake.nix:6:19:
            5|       devShells.x86_64-linux = {
            6|         default = import ./dx/shell.nix { };
             |                   ^

       \u{2026} while calling the 'derivationStrict' builtin
         at \u{ab}nix-internal\u{bb}/derivation-internal.nix:37:12:

       error: undefined variable 'missingName'
       at /nix/store/00000000000000000000000000000000-nixpkgs/lib/a.nix:3:42:
            3|   helper = name: at ROOT/dx/shell.nix:9:9:
";

fn place(path: &str, line: u32, column: Option<u32>) -> ShellPlace {
	ShellPlace {
		column,
		line,
		path: PathBuf::from(path),
	}
}

fn found(text: &str, root: &Path) -> Option<ShellPlace> {
	innermost_place(&text.replace("ROOT", &root.to_string_lossy()), root)
}

#[test]
fn innermost_place_inside_the_project_wins() {
	let root = Path::new("/a/my repo:1");
	assert_eq!(found(TRACE, root), Some(place("flake.nix", 6, Some(19))));
	let deeper = format!("{TRACE}\n  at ROOT/dx/shell.nix:3:42:\n  at /etc/x.nix:1:1:");
	assert_eq!(
		found(&deeper, root),
		Some(place("dx/shell.nix", 3, Some(42)))
	);
}

#[test]
fn place_may_have_no_column() {
	let root = Path::new("/a/repo");
	assert_eq!(
		found("at ROOT/flake.nix:12", root),
		Some(place("flake.nix", 12, None))
	);
	assert_eq!(
		found("at ROOT/flake.nix:12:3", root),
		Some(place("flake.nix", 12, Some(3)))
	);
}

#[test]
fn reference_to_the_project_is_read_and_another_one_is_not() {
	let root = Path::new("/a/repo");
	for (text, expected) in [
		(
			"at \u{ab}git+file:///a/repo?ref=refs/heads/main&rev=5483ac25\u{bb}/dx/shell.nix:4:1:",
			Some(place("dx/shell.nix", 4, Some(1))),
		),
		(
			"at \u{ab}path:/a/repo\u{bb}/flake.nix:4:1",
			Some(place("flake.nix", 4, Some(1))),
		),
		("at \u{ab}github:a/repo\u{bb}/flake.nix:4:1", None),
		("at \u{ab}git+file:///a/other\u{bb}/flake.nix:4:1", None),
		("at \u{ab}string\u{bb}:4:1", None),
	] {
		assert_eq!(innermost_place(text, root), expected, "{text}");
	}
}

#[test]
fn copy_in_the_store_counts_when_the_project_has_that_file() {
	let sandbox = ShellSandbox::new();
	let text =
		|path: &str| format!("at /nix/store/00000000000000000000000000000000-source/{path}:12:3:");
	assert_eq!(
		found(&text("flake.nix"), sandbox.root()),
		Some(place("flake.nix", 12, Some(3)))
	);
	assert_eq!(found(&text("lib/absent.nix"), sandbox.root()), None);
	assert_eq!(found("at /nix/store:12:3:", sandbox.root()), None);
}

#[test]
fn place_through_a_link_to_the_project_is_found() {
	let sandbox = ShellSandbox::new();
	let link = sandbox.root().with_file_name("link");
	symlink(sandbox.root(), &link).unwrap();
	let text = format!("at {root}/flake.nix:2:1:", root = sandbox.root().display());
	assert_eq!(
		innermost_place(&text, &link),
		Some(place("flake.nix", 2, Some(1)))
	);
	fs::remove_file(link).unwrap();
}

#[test]
fn text_that_names_no_place_gives_none() {
	let root = Path::new("/a/repo");
	for text in [
		"",
		"error: cannot connect",
		"at ROOT:1:2:",
		"at ROOT/flake.nix:0:1:",
		"at ROOT/flake.nix",
		"at ROOTsitory/flake.nix:1:1",
		"looked at ROOT/flake.nix:1:1",
	] {
		assert_eq!(found(text, root), None, "{text}");
	}
}
