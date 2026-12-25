use std::fs;

use jiff::SignedDuration;

use crate::sandbox::{Sandbox, command};

const PROXY: &str = "[ \"$RUSTUP_AUTO_INSTALL\" = 0 ] || exit 3
echo asked >>\"$RUSTUP_HOME/log\"
read -r version <\"$RUSTUP_HOME/default\"
[ -f rust-toolchain ] && read -r version <rust-toolchain
echo \"${0##*/} ${RUSTUP_TOOLCHAIN:-$version}\"";

fn with_rustup() -> Sandbox {
	let mut sandbox = Sandbox::new();
	drop(sandbox.script("home/.cargo/bin/rustup", PROXY));
	sandbox.link("home/.cargo/bin/rustc", "rustup");
	sandbox.link("home/.cargo/bin/cargo", "rustup");
	drop(sandbox.write("home/.rustup/default", "1.90\n"));
	let bin = sandbox.path("home/.cargo/bin");
	sandbox.search_in(&[bin.as_os_str()]);
	sandbox
}

#[test]
fn proxy_is_keyed_by_the_toolchain_it_picks() {
	let mut sandbox = with_rustup();
	let check = command(&["cargo"]);
	let mut seen_list = Vec::new();
	let mut told = |place: &mut Sandbox| {
		place.now = place.now.checked_add(SignedDuration::from_secs(1)).unwrap();
		let part = place.part(&check, "program cargo");
		assert_eq!(place.part(&check, "program cargo"), part);
		assert!(!part.starts_with("unknown"), "{part}");
		assert!(!seen_list.contains(&part), "{part}");
		seen_list.push(part);
	};
	told(&mut sandbox);
	drop(sandbox.write("home/.rustup/default", "1.91\n"));
	told(&mut sandbox);
	drop(sandbox.write("root/rust-toolchain", "1.80\n"));
	told(&mut sandbox);
	sandbox.set("RUSTUP_TOOLCHAIN", "nightly");
	told(&mut sandbox);
	let log = fs::read_to_string(sandbox.path("home/.rustup/log")).unwrap();
	assert_eq!(log.lines().count(), 4);
}
