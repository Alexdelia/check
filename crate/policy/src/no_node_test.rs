use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::FileState;
use crate::Policy::NoNode;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn no_node_refuses_a_node_path_whatever_its_content() {
	for path in [
		"package.json",
		"Package.json",
		"sub/package.json",
		"package-lock.json",
		"npm-shrinkwrap.json",
		"yarn.lock",
		"pnpm-lock.yaml",
		"bun.lock",
		"bun.lockb",
		"bunfig.toml",
		"node_modules/x/a.ts",
		"sub/Node_Modules/a.ts",
		"a.js",
		"A.JS",
		"a.mjs",
		"a.cjs",
		"a.jsx",
		"c d.js",
		".js",
	] {
		assert_eq!(report(&NoNode, path, b"x\0"), ["1: node file"], "{path}");
	}
	let not_utf8 = Path::new(OsStr::from_bytes(b"\xff.js"));
	assert_eq!(NoNode.judge(not_utf8, b"", &FileState::default()).len(), 1);
}

#[test]
fn no_node_accepts_another_path() {
	for path in [
		"a.ts",
		"a b.ts",
		"tsconfig.json",
		"a.md",
		"my-package.json",
		"node_modules",
		"node_modules.ts",
		"a.json",
	] {
		assert_accepted(&NoNode, path, &["npm\n"]);
	}
}

#[test]
fn no_node_refuses_a_node_word_in_nix() {
	assert_refused(
		&NoNode,
		"a.nix",
		&[
			"packages = [ pkgs.nodejs ];\n",
			"packages = [ pkgs.nodejs_22 ];\n",
			"a = pkgs.buildNpmPackage { };\n",
			"a = \"npm test\";\n",
			"packages = [ pkgs.pnpm ];\n",
			"x = pkgs.pnpm_9;\n",
			"x = pkgs.npmHooks.npmConfigHook;\n",
			"packages = [ pkgs.yarn ];\n",
			"x = pkgs.yarn2nix;\n",
			"x = pkgs.node2nix;\n",
			"x = pkgs.nodePackages.typescript;\n",
			"x = pkgs.corepack_22;\n",
			"packages = [ pkgs.bun ];\n",
			"packages = [ pkgs.bun_1 ];\n",
			"x\0\npackages = [ pkgs.nodejs ];\n",
			"\u{2014}yarn\n",
			"npm",
		],
	);
	assert_refused(&NoNode, "a.nix", &[b"\xffnpm\n"]);
	assert_refused(&NoNode, "-n.nix", &["packages = [ pkgs.nodejs ];\n"]);
	assert_refused(&NoNode, "A.NIX", &["packages = [ pkgs.nodejs ];\n"]);
}

#[test]
fn no_node_accepts_a_close_word_in_nix() {
	assert_accepted(
		&NoNode,
		"a.nix",
		&[
			"packages = [ pkgs.ripgrep ];\n",
			"x = pkgs.bundler;\n",
			"x = node;\n",
			"x = bun_;\n",
			"x = NPM;\n",
			"\u{e9}yarn\n",
			"",
		],
	);
	assert_accepted(&NoNode, "-n.nix", &["packages = [ pkgs.ripgrep ];\n"]);
}

#[test]
fn no_node_names_the_word_and_its_position() {
	assert_eq!(
		report(
			&NoNode,
			"a.nix",
			b"x = 1;\n\xc3\xa9 \xff pkgs.nodejs_22 yarn\n"
		),
		["2:10: node tool `nodejs_22`", "2:20: node tool `yarn`"]
	);
}
