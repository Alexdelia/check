use std::fs;
use std::path::{Path, PathBuf};

const KEY_LIST: [&str; 9] = [
	"batch",
	"exclude",
	"finding_exit",
	"input",
	"parser",
	"pass_env",
	"pass_exit",
	"program",
	"timeout",
];

fn source_list(folder: &Path) -> Vec<PathBuf> {
	fs::read_dir(folder)
		.unwrap()
		.map(|entry| entry.unwrap().path())
		.flat_map(|path| {
			if path.is_dir() {
				source_list(&path)
			} else {
				vec![path]
			}
		})
		.filter(|path| {
			let name = path.to_string_lossy();
			name.ends_with(".rs") && !name.ends_with("_test.rs") && !name.contains("test_support")
		})
		.collect()
}

fn is_key_without_table(line: &str) -> bool {
	let names_key = KEY_LIST.iter().any(|key| {
		line.split_once(&format!("{key} = "))
			.is_some_and(|(before, _)| before.contains('"') && !before.ends_with("let "))
	});
	names_key && !line.contains("[check.")
}

#[test]
fn every_text_that_names_a_key_names_its_table() {
	let crate_folder = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
	let mut line_count = 0_usize;
	for name in ["engine", "judge"] {
		for path in source_list(&crate_folder.join(name).join("src")) {
			let text = fs::read_to_string(&path).unwrap();
			for line in text.lines() {
				line_count += usize::from(line.contains("[check."));
				assert!(
					!is_key_without_table(line),
					"{path}: {line}",
					path = path.display()
				);
			}
		}
	}
	assert!(
		line_count >= 5,
		"the texts are somewhere else: {line_count}"
	);
}
