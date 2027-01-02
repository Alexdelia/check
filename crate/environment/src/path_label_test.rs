use std::path::Path;

use crate::path_label;

#[test]
fn path_is_named_by_its_place_and_a_package_by_its_name() {
	let label = |path: &str| path_label(Path::new(path), Path::new("/h/p"), Path::new("/h"));
	for (path, wanted) in [
		("", "."),
		("/h/p", "."),
		("src/a.py", "src/a.py"),
		("/h/p/src/a.py", "src/a.py"),
		("/h/.config/app.toml", "~/.config/app.toml"),
		("/etc/hosts", "/etc/hosts"),
		(
			".venv/lib/python3.13/site-packages/requests/api.py",
			".venv: requests",
		),
		(
			".venv/lib/python3.13/site-packages/requests-2.31.0.dist-info/RECORD",
			".venv: requests",
		),
		(".venv/lib/python3.13/site-packages/six.py", ".venv: six"),
		("/h/env/lib/python3.13/site-packages/six.py", "~/env: six"),
		("/usr/lib/python3/dist-packages/six.py", "/usr: six"),
		(
			".venv/lib/python3.13/site-packages",
			".venv/lib/python3.13/site-packages",
		),
	] {
		assert_eq!(label(path), wanted);
	}
}
