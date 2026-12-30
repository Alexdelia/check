use std::path::Path;

use crate::nix_store::is_in_store;

#[test]
fn only_what_the_store_holds_can_never_change() {
	for (path, is_fixed) in [
		("/nix/store/1-rule/rule.toml", true),
		("/nix/store/1-rule", true),
		("/nix/store", false),
		("/nix/store/../../home/rule.toml", false),
		("/nix/storehouse/rule.toml", false),
		("/home/nix/store/rule.toml", false),
		("nix/store/rule.toml", false),
	] {
		assert_eq!(is_in_store(Path::new(path)), is_fixed, "{path}");
	}
}
