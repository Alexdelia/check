use std::env;
use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

const FOLDER: &str = "preset";
const OUTPUT: &str = "preset_text.rs";

fn main() -> Result<(), Box<dyn Error>> {
	println!("cargo::rerun-if-changed={FOLDER}");
	let folder = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join(FOLDER);
	let mut row_list = Vec::new();
	for entry in fs::read_dir(&folder)? {
		row_list.push(row(&entry?.path())?);
	}
	row_list.sort_unstable();
	let text = format!("&[\n{row}\n]\n", row = row_list.join("\n"));
	fs::write(Path::new(&env::var("OUT_DIR")?).join(OUTPUT), text)?;
	Ok(())
}

fn row(path: &Path) -> Result<String, String> {
	let name = path.file_stem().and_then(OsStr::to_str).unwrap_or_default();
	let is_named = name.starts_with(|first: char| first.is_ascii_lowercase())
		&& name
			.bytes()
			.all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'));
	if !is_named || path.extension() != Some(OsStr::new("toml")) {
		return Err(format!(
			"{path} is no preset: its name is <name>.toml, of a-z 0-9 -",
			path = path.display()
		));
	}
	let place = path
		.to_str()
		.ok_or_else(|| format!("{path} is no text", path = path.display()))?;
	Ok(format!("\t({name:?}, include_str!({place:?})),"))
}
