use std::fs;

use capture::Captured;

use crate::project::Project;
use crate::started::Started;

pub(crate) const FORCE: [&str; 3] = ["run", "full", "force"];
pub(crate) const FULL: [&str; 2] = ["run", "full"];
pub(crate) const HOOK: [&str; 2] = ["hook", "pre-commit"];
pub(crate) const LOG: &str = "gated.log";
pub(crate) const WHOLE: &str = "[check.a]\ncommand = [\"gated\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\nstage = \"commit\"\n";
const GATED: &str = r#"
echo "run $*" >>"$top/gated.log"
if [ "$(wc --lines <"$top/gated.log")" -le "$(<"$top/gate.count")" ]; then
	echo go >"$top/started"
	read -r _ <"$top/gate"
fi
"#;

pub(crate) fn gated_project(setting: &str, body: &str) -> Project {
	let project = Project::new(setting);
	project.tool("gated", &format!("{GATED}{body}"));
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	fs::write(project.path("gate.count"), "0").unwrap();
	project.write("a.txt", "a\n");
	project.write("notes.md", "n\n");
	project.commit("files");
	project
}

pub(crate) fn when_changed(
	project: &Project,
	argument_list: &[&str],
	count: usize,
	change: &dyn Fn(usize),
) -> Captured {
	let known = project.line_count(LOG);
	fs::write(
		project.path("gate.count"),
		known.saturating_add(count).to_string(),
	)
	.unwrap();
	let run = Started::new(project, &format!("run{known}"), argument_list);
	for turn in 0..count {
		drop(fs::read(project.path("started")).unwrap());
		change(turn);
		fs::write(project.path("gate"), "go\n").unwrap();
	}
	run.end()
}

pub(crate) fn saved_note(project: &Project) -> impl Fn(usize) {
	let run_count = project.line_count(LOG);
	move |turn| project.write("notes.md", &format!("saved {run_count} {turn}\n"))
}
