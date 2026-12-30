use std::path::Path;

use crate::FileRule;

const INCLUDE_LIST: [&[&str]; 28] = [
	&["/web/"],
	&["/web/**"],
	&["web/**/*.ts"],
	&["/web/src/a.ts"],
	&["/web/src/a.ts", "/web/src/b.ts"],
	&["/web/src/*.ts", "/web/test/*.ts"],
	&["/web/", "/app/"],
	&["/web/", "!web/src"],
	&["!web/src", "/web/"],
	&["web"],
	&["web/"],
	&["/web"],
	&["web/src"],
	&["web/src/"],
	&["./web/src"],
	&["web/./src"],
	&["{web,app}/src"],
	&["web{,/src}"],
	&["web/{src/a,test/b}"],
	&["web/{src,test/b}/"],
	&["/w?b/src"],
	&["/w[e]b/src"],
	&["\\web/src"],
	&["**/src"],
	&["*/src/"],
	&["*.ts", "/web/"],
	&["!web"],
	&[],
];

const PATH_LIST: [&str; 15] = [
	"web",
	"web/a.ts",
	"web/src",
	"web/src/a.ts",
	"web/src/b.ts",
	"web/src/deep/c.ts",
	"web/test/a.ts",
	"web/test/b",
	"web/test/b/c",
	"web0/src/a.ts",
	"web.ts",
	"app/src/a.ts",
	"app/web/src/a.ts",
	"src/a.ts",
	"a.ts",
];

fn rule(include: &[&str]) -> FileRule {
	let owned: Vec<String> = include.iter().map(|&text| text.to_owned()).collect();
	FileRule::new(&owned, &[]).unwrap()
}

#[test]
fn no_selected_path_lies_outside_of_the_folder() {
	for include in INCLUDE_LIST {
		let rule = rule(include);
		for path in PATH_LIST.map(Path::new) {
			let is_inside = rule
				.folder()
				.is_none_or(|folder| path != folder && path.starts_with(folder));
			assert!(
				is_inside || !rule.selects(path),
				"{include:?} {path:?} {folder:?}",
				folder = rule.folder(),
			);
		}
	}
}

#[test]
fn folder_of_a_sub_project_is_found() {
	for (include, folder) in [
		(&["/web/"][..], Some("web")),
		(&["/web/**"], Some("web")),
		(&["web/**/*.ts"], Some("web")),
		(&["/web/", "!web/src"], Some("web")),
		(&["/web/src/*.ts", "/web/test/*.ts"], Some("web")),
		(&["/web/src/a.ts"], Some("web/src")),
		(&["web/src/"], Some("web/src")),
		(&["web/"], None),
		(&["/web"], None),
		(&["/web/", "/app/"], None),
		(&["/web/", "*.ts"], None),
	] {
		assert_eq!(rule(include).folder(), folder.map(Path::new), "{include:?}");
	}
}

#[test]
fn rule_that_looks_further_than_its_patterns_has_no_folder() {
	let known = rule(&["/web/"]);
	let with_shebang = FileRule {
		shebang_list: vec!["bash".to_owned()],
		..known.clone()
	};
	let with_addition = FileRule {
		addition: Some(Box::new(rule(&["/app/"]))),
		..known
	};

	assert_eq!(with_shebang.folder(), None);
	assert_eq!(with_addition.folder(), None);
}
