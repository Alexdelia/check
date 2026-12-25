use crate::nix_base::{NixBase, NixResolver};
use crate::nix_binding::NixBinding;

fn resolved(text: &str, expression: &str) -> NixBase {
	NixResolver::of(text.as_bytes(), &NixBinding::default()).resolved(expression.as_bytes(), 0)
}

#[test]
fn name_of_the_root_is_followed() {
	for (text, expression) in [
		("", "self"),
		("", "(self)"),
		("", "toString self"),
		("", "builtins.toString (self)"),
		("", "self.outPath"),
		("", "self.sourceInfo.outPath"),
		("", "inputs.self.sourceInfo"),
		("let root = self; in", "root"),
		("let root = self; top = root; in", "top"),
		("let root = \"${self}\"; in", "root.outPath"),
		("{ root ? self }:", "root"),
		("let inherit (self) outPath; in", "outPath"),
		("let inherit (inputs) self; in", "self"),
	] {
		assert_eq!(
			resolved(text, expression),
			NixBase::Root,
			"{text} {expression}"
		);
	}
	assert_eq!(
		resolved("root = ./.;", "root"),
		NixBase::Folder("./.".into())
	);
}

#[test]
fn value_made_from_the_root_is_in_doubt() {
	for (text, expression) in [
		("src = lib.cleanSource ./.;", "src"),
		("src = builtins.path { path = self; };", "src"),
		("a = if b then ./. else self;", "a"),
		("a = self; } { a = pkgs.b;", "a"),
	] {
		assert_eq!(
			resolved(text, expression),
			NixBase::Derived,
			"{text} {expression}"
		);
	}
}

#[test]
fn other_value_names_no_place_of_the_flake() {
	for (text, expression) in [
		("", "pkgs.hello"),
		("", "self.packages.x"),
		("", "/etc"),
		("inputs.crane.url = \"x\";", "crane"),
		("crane.url = \"x\";", "crane"),
		("tool = pkgs.hello;", "tool"),
		("tool = pkgs.hello;", "tool.bin"),
	] {
		assert_eq!(
			resolved(text, expression),
			NixBase::Foreign,
			"{text} {expression}"
		);
	}
	for (text, expression) in [
		("tool = pkgs.callPackage ./tool.nix { };", "tool"),
		("map (name: name)", "name"),
		(
			"vendor = (craneFor pkgs).vendorCargoDeps { src = ./.; };",
			"vendor",
		),
		("a = a;", "a"),
		("a = f \"${a}/bin/a\";", "a"),
		("", "argument.place"),
	] {
		assert_eq!(
			resolved(text, expression),
			NixBase::Vague,
			"{text} {expression}"
		);
	}
	assert_eq!(resolved("{ root }: 1", "root"), NixBase::Argument);
}
