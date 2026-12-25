const EVERY_FILE: &str = "**";
const TAG_LIST: [(&str, &[&str]); 24] = [
	("bash", &["*.bash", "*.sh"]),
	("c", &["*.c", "*.h"]),
	("c++", &["*.cc", "*.cpp", "*.hpp"]),
	("css", &["*.css"]),
	("dockerfile", &["*.dockerfile", "Dockerfile"]),
	("file", &[EVERY_FILE]),
	("go", &["*.go"]),
	("html", &["*.htm", "*.html"]),
	("java", &["*.java"]),
	("javascript", &["*.cjs", "*.js", "*.mjs"]),
	("json", &["*.json"]),
	("jsx", &["*.jsx"]),
	("lua", &["*.lua"]),
	("markdown", &["*.markdown", "*.md"]),
	("nix", &["*.nix"]),
	("pyi", &["*.pyi"]),
	("python", &["*.py", "*.pyi"]),
	("rust", &["*.rs"]),
	("shell", &["*.bash", "*.sh"]),
	("text", &[EVERY_FILE]),
	("toml", &["*.toml"]),
	("ts", &["*.ts"]),
	("tsx", &["*.tsx"]),
	("yaml", &["*.yaml", "*.yml"]),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UnknownTag(pub String);

pub(crate) fn tag_glob_list(
	every_list: &[String],
	either_list: &[String],
) -> Result<Vec<String>, UnknownTag> {
	let mut narrowed: Vec<String> = Vec::new();
	for tag in either_list {
		narrowed.extend(globs(tag)?.iter().map(|&glob| glob.to_owned()));
	}
	for tag in every_list {
		let glob_list = globs(tag)?;
		if glob_list.contains(&EVERY_FILE) {
			continue;
		}
		if !narrowed.is_empty() {
			return Err(UnknownTag(tag.clone()));
		}
		narrowed.extend(glob_list.iter().map(|&glob| glob.to_owned()));
	}
	narrowed.sort_unstable();
	narrowed.dedup();
	if narrowed.iter().any(|glob| glob == EVERY_FILE) {
		narrowed.clear();
	}
	Ok(narrowed)
}

fn globs(tag: &str) -> Result<&'static [&'static str], UnknownTag> {
	TAG_LIST
		.iter()
		.find(|&&(known, _)| known == tag)
		.map(|&(_, glob_list)| glob_list)
		.ok_or_else(|| UnknownTag(tag.to_owned()))
}
