use std::collections::BTreeSet;
use std::path::Path;

use setting::FileRule;

use super::file_tag::tag_glob_list;
use super::tag_extension::EXTENSION_LIST;
use super::tag_name::NAME_LIST;
use crate::test_support::sample_repository::SampleRepository;

const EXTENSION_COUNT: usize = 342;
const NAME_COUNT: usize = 96;

fn glob_list(tag: &str, file_list: &[&str]) -> Vec<String> {
	let whole: Vec<(&str, &str)> = file_list.iter().map(|&name| (name, "")).collect();
	let sample = SampleRepository::new(&whole, &[]);
	tag_glob_list(&[], &[tag.to_owned()], &sample.view).unwrap()
}

fn word_count(table: &'static [(&str, &str)]) -> usize {
	table
		.iter()
		.flat_map(|(_, text)| text.split(' '))
		.collect::<BTreeSet<_>>()
		.len()
}

#[test]
fn table_holds_every_name_of_the_library_it_is_taken_from() {
	assert_eq!(word_count(&EXTENSION_LIST), EXTENSION_COUNT);
	assert_eq!(word_count(&NAME_LIST), NAME_COUNT);
}

#[test]
fn file_type_has_every_name_of_its_files() {
	for (tag, wanted) in [
		(
			"python",
			".pdbrc *.gyp *.gypi *.py *.pyt *.pyw *.tac *.wsgi wscript",
		),
		(
			"ini",
			".codespellrc .coveragerc .gitconfig .isort.cfg .pypirc pylintrc *.ini setup.cfg",
		),
		("json", "Pipfile.lock *.jsonld *.json"),
		("ruby", "Vagrantfile *.rake config.ru *.rb"),
		("zsh", ".zprofile .zlogin .zlogout .zshrc *.zsh"),
		("shell", ".zprofile .cshrc direnvrc .profile *.sh *.bash"),
		("plain-text", "LICENSE LICENSE.* README README.* *.txt"),
		("c++", "*.ixx *.ccm *.ino *.mm *.cpp"),
		("xml", "*.csproj *.xsl *.svg *.xml"),
		("yaml", ".ansible-lint *.yml *.yaml"),
		(
			"dockerfile",
			"Dockerfile Dockerfile.* *.Dockerfile Containerfile",
		),
	] {
		let found = glob_list(tag, &[]);
		for glob in wanted.split(' ') {
			assert!(
				found.iter().any(|known| known == glob),
				"{tag}: {glob}: {found:?}"
			);
		}
	}
}

#[test]
fn name_that_belongs_to_another_type_is_left_to_it() {
	let file_list = ["Gemfile.lock", "Pipfile.dev", "Pipfile.lock", "b/Pipfile"];
	let toml = glob_list("toml", &file_list);
	assert!(
		["Pipfile", "Pipfile.dev"]
			.iter()
			.all(|name| toml.iter().any(|glob| glob == name)),
		"{toml:?}"
	);
	for (tag, other) in [("toml", "Pipfile.lock"), ("ruby", "Gemfile.lock")] {
		let found = FileRule::new(&glob_list(tag, &file_list), &[]).unwrap();
		assert!(!found.selects(Path::new(other)), "{tag}: {other}");
	}
	let json = FileRule::new(&glob_list("json", &file_list), &[]).unwrap();
	assert!(json.selects(Path::new("a/Pipfile.lock")));
}

#[test]
fn file_with_an_unusual_name_of_its_type_is_added() {
	let found = glob_list("python", &["a/B.PY", "a/c.Py", "a/d.py", "e.TXT"]);
	assert!(found.contains(&"*.PY".to_owned()), "{found:?}");
	assert!(found.contains(&"*.Py".to_owned()), "{found:?}");
	assert!(!found.contains(&"*.TXT".to_owned()), "{found:?}");
	let named = glob_list("dockerfile", &["x/a.Dockerfile.[b]"]);
	assert!(
		named.contains(&"a.Dockerfile.\\[b\\]".to_owned()),
		"{named:?}"
	);
}
