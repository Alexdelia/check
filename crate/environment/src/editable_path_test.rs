use std::fs;
use std::path::{Path, PathBuf};

use crate::EditablePath;
use crate::test_support::{Sandbox, command};

const SITE: &str = "work/one/.venv/lib/python3.13/site-packages";

const CASE_LIST: [Case; 8] = [
	Case {
		file_list: &[("_proj.pth", "{wt}/src")],
		kind: "hatchling",
		moved_list: &[],
		path_list: &["{copy}/src"],
	},
	Case {
		file_list: &[
			(
				"_editable_impl_proj.py",
				"MAP = {'proj': '{wt}/src/proj/__init__.py'}\n",
			),
			("_proj.pth", "import _editable_impl_proj"),
		],
		kind: "hatchling with a finder, pdm",
		moved_list: &["_editable_impl_proj.py"],
		path_list: &["{import}"],
	},
	Case {
		file_list: &[("proj.pth", "{wt}\n")],
		kind: "flit, poetry",
		moved_list: &[],
		path_list: &["{copy}"],
	},
	Case {
		file_list: &[
			(
				"__editable___proj_1_finder.py",
				"MAPPING = {'proj': '{wt}/src/proj'}\n",
			),
			(
				"__editable__.proj-1.pth",
				"import __editable___proj_1_finder; __editable___proj_1_finder.install()",
			),
		],
		kind: "setuptools",
		moved_list: &["__editable___proj_1_finder.py"],
		path_list: &["{import}"],
	},
	Case {
		file_list: &[("__editable__.proj-1.pth", "{wt}/src\n")],
		kind: "setuptools with a folder",
		moved_list: &[],
		path_list: &["{copy}/src"],
	},
	Case {
		file_list: &[
			(
				"_proj_editable.py",
				"install({'proj': '{wt}/src/proj/a.py'}, {}, '{wt}/build')\n",
			),
			("_proj_editable.pth", "import _proj_editable\n"),
		],
		kind: "scikit-build-core",
		moved_list: &["_proj_editable.py"],
		path_list: &["{import}"],
	},
	Case {
		file_list: &[
			(
				"easy-install.pth",
				"{wt}/one\n/elsewhere\n# {wt}\n{wt}/two\n",
			),
			("six.py", "one = 1\n"),
			("near.py", "place = '{wt}-other/src'\n"),
		],
		kind: "several, and what is no part of the project",
		moved_list: &[],
		path_list: &["{copy}/one", "{copy}/two"],
	},
	Case {
		file_list: &[("relative.pth", "../../../../src\n.\n")],
		kind: "relative",
		moved_list: &[],
		path_list: &["{copy}/src"],
	},
];

struct Case {
	file_list: &'static [(&'static str, &'static str)],
	kind: &'static str,
	moved_list: &'static [&'static str],
	path_list: &'static [&'static str],
}

fn found(sandbox: &Sandbox, argv: &[&str]) -> EditablePath {
	sandbox
		.environment(&command(argv))
		.shared
		.editable_path(&sandbox.path("copy"), &sandbox.path("import"))
		.unwrap()
}

#[test]
fn code_of_the_copy_wins_over_each_kind_of_install() {
	for case in &CASE_LIST {
		let sandbox = Sandbox::new();
		drop(sandbox.python("work/one/.venv"));
		for folder in ["src", "one", "two"] {
			fs::create_dir_all(sandbox.root.join(folder)).unwrap();
		}
		let place = |text: &str| {
			text.replace("{wt}", sandbox.root.to_str().unwrap())
				.replace("{copy}", sandbox.path("copy").to_str().unwrap())
				.replace("{import}", sandbox.path("import").to_str().unwrap())
		};
		for (name, text) in case.file_list {
			drop(sandbox.write(&format!("{SITE}/{name}"), &place(text)));
		}
		for argv in [["pytest"].as_slice(), &["uv", "run", "pytest"]] {
			let _: Option<()> = fs::remove_dir_all(sandbox.path("import")).ok();
			let editable = found(&sandbox, argv);
			let path_list: Vec<PathBuf> = case
				.path_list
				.iter()
				.map(|text| PathBuf::from(place(text)))
				.collect();
			assert_eq!(editable.path_list, path_list, "{kind}", kind = case.kind);
			let name_list: Vec<&Path> = editable
				.copied_list
				.iter()
				.map(|(copy, origin)| {
					assert_eq!(copy.file_name(), origin.file_name());
					let text = fs::read_to_string(copy).unwrap();
					assert!(!text.contains(sandbox.root.to_str().unwrap()), "{text}");
					assert!(
						text.contains(sandbox.path("copy").to_str().unwrap()),
						"{text}"
					);
					Path::new(copy.file_name().unwrap())
				})
				.collect();
			assert_eq!(
				name_list,
				case.moved_list.iter().map(Path::new).collect::<Vec<_>>(),
				"{kind}",
				kind = case.kind
			);
		}
	}
}
