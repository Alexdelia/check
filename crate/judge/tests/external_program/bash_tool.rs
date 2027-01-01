use std::fs;

use capture::{Captured, StepEnd};
use finding::ProjectFile;
use futures::executor::block_on;
use futures::future::join;
use judge::{CommandRequest, judge_command};
use tokio::sync::Semaphore;
use verdict::{JudgeEnd, Judgment, Subject};

use crate::project::{Project, failed_list, file};
use crate::steady_step::SteadyStep;

const SETTING: &str = "[check.tool]\ncommand = [\"bash\", \"{root}/tool.sh\", \"{file}\"]\nfile = [\"*.sh\"]\ninput = []\nbatch = true\nparser = \"gcc\"\n";
const TOOL: &str = r#"
here=$(dirname "$0")
touch "$here/running/$$"
set -- "$@"
running=("$here"/running/*)
echo "${#running[@]} $#" >> "$here/log"
code=0
for name in "$@"; do
	read -r word < "$name"
	case $word in
		bad) echo "$name:1: error: broken"; code=1 ;;
		silent) code=1 ;;
		crash) kill -SEGV $$ ;;
		slow) sleep 0.05 ;;
	esac
done
rm "$here/running/$$"
exit "$code"
"#;

fn log_list(project: &Project) -> Vec<(usize, usize)> {
	fs::read_to_string(project.root().join("log"))
		.unwrap()
		.lines()
		.map(|line| {
			let (running, file) = line.split_once(' ').unwrap();
			(running.parse().unwrap(), file.parse().unwrap())
		})
		.collect()
}

fn project(file_list: &[(&[u8], &str)]) -> Project {
	let project = Project::new(SETTING);
	project.write("tool.sh", TOOL);
	fs::create_dir_all(project.root().join("running")).unwrap();
	for (name, content) in file_list {
		project.write(name, content);
	}
	project
}

#[test]
fn odd_names_get_their_own_verdict() {
	let good_list: [&[u8]; 5] = [b"a b.sh", b"-n", b"{file}", b"$HOME", b"new\nline"];
	let bad_list: [&[u8]; 6] = [
		b"--help",
		b"it's",
		b"\xff\xfe.sh",
		b"{root}",
		b"a:1: b",
		b"bad\nline",
	];
	let mut project = project(&[]);
	project.permit_count = 1;
	for name in good_list {
		project.write(name, "good\n");
	}
	for name in bad_list {
		project.write(name, "bad\n");
	}
	let judgment = project.judge(&[&good_list[..], &bad_list[..]].concat());
	assert_eq!(judgment.end, JudgeEnd::Judged);
	let mut failed = failed_list(&judgment);
	failed.sort();
	let mut expected = bad_list.map(file).to_vec();
	expected.sort();
	assert_eq!(failed, expected);
	assert_eq!(judgment.passed_list.len(), good_list.len());
}

#[test]
fn thousands_of_files_go_through_a_few_processes() {
	let name_list: Vec<String> = (0_i32..5000_i32)
		.map(|number| format!("{number:04}.sh"))
		.collect();
	let project = project(&[]);
	for (number, name) in name_list.iter().enumerate() {
		project.write(
			name,
			if number.is_multiple_of(1000) {
				"bad\n"
			} else {
				"good\n"
			},
		);
	}
	let reference_list: Vec<&[u8]> = name_list.iter().map(String::as_bytes).collect();
	let judgment = project.judge(&reference_list);
	assert_eq!(judgment.end, JudgeEnd::Judged);
	assert_eq!(judgment.failed_list.len(), 5);
	assert_eq!(judgment.passed_list.len(), 4995);
	let log = log_list(&project);
	assert!(log.len() <= 16, "{log:?}");
	assert!(log.iter().all(|(running, _)| *running <= 4), "{log:?}");
}

#[test]
fn processes_never_exceed_the_permits() {
	let name_list: Vec<String> = (0_i32..24_i32)
		.map(|number| format!("{number}.sh"))
		.collect();
	let mut project = project(&[]);
	project.permit_count = 3;
	for name in &name_list {
		project.write(name, "slow\n");
	}
	let reference_list: Vec<&[u8]> = name_list.iter().map(String::as_bytes).collect();
	assert!(project.judge(&reference_list).passed());
	assert!(log_list(&project).iter().all(|(running, _)| *running <= 3));
}

#[test]
fn crash_in_a_batch_passes_nothing_of_it() {
	let project = project(&[(b"a.sh", "good\n"), (b"b.sh", "crash\n")]);
	let judgment = project.judge(&[b"a.sh", b"b.sh"]);
	let JudgeEnd::Broken(breakage) = &judgment.end else {
		panic!("{judgment:#?}");
	};
	assert!(breakage.message.ends_with("was killed by a signal"));
	assert_eq!(judgment.passed_list, []);
	assert_eq!(judgment.failed_list, []);
}

#[test]
fn stop_half_way_keeps_only_what_ran() {
	let name_list: Vec<String> = (0_i32..40_i32)
		.map(|number| format!("{number:02}.sh"))
		.collect();
	let mut project = project(&[]);
	project.permit_count = 1;
	for name in &name_list {
		project.write(name, "good\n");
	}
	let reference_list: Vec<&[u8]> = name_list.iter().map(String::as_bytes).collect();
	let mut whole = project.command();
	whole.file_limit = Some(10);
	project.check.kind = setting::Kind::Command(whole);
	let step = SteadyStep::with(|count, _| (count == 2).then_some(StepEnd::Stopped));
	let judgment = project.judge_with(&reference_list, &step);
	assert_eq!(judgment.end, JudgeEnd::Stopped);
	assert!(!judgment.passed());
	assert_eq!(judgment.passed_list.len(), 20);
	assert_eq!(step.label_list().len(), 3);
}

#[test]
fn output_cut_by_a_limit_is_no_verdict() {
	let project = project(&[(b"a.sh", "good\n"), (b"b.sh", "bad\n")]);
	let step = SteadyStep::with(|_, _| {
		Some(StepEnd::Ran(Captured {
			code: None,
			stderr: Vec::new(),
			stdout: b"a.sh:1: bro".to_vec(),
		}))
	});
	let judgment = project.judge_with(&[b"a.sh", b"b.sh"], &step);
	assert!(matches!(judgment.end, JudgeEnd::Broken(_)));
	assert_eq!(
		(judgment.failed_list.len(), judgment.passed_list.len()),
		(0, 0)
	);
}

#[test]
fn program_that_is_not_there_or_not_executable_is_broken() {
	for argv in ["no-such-tool", "{root}/tool.sh"] {
		let mut project = project(&[(b"a.sh", "good\n")]);
		let mut command = project.command();
		command.argv = vec![argv.to_owned()];
		project.check.kind = setting::Kind::Command(command);
		let judgment = project.judge(&[b"a.sh"]);
		let JudgeEnd::Broken(breakage) = &judgment.end else {
			panic!("{judgment:#?}");
		};
		assert!(breakage.missing_program.is_some());
		assert_eq!(judgment.passed_list, []);
	}
}

#[test]
fn checks_that_share_a_file_and_the_permits_keep_their_own_verdict() {
	let strict = project(&[(b"a.sh", "bad\n"), (b"b.sh", "good\n")]);
	let mut loose = strict.command();
	loose.argv = vec!["test".to_owned(), "-s".to_owned(), "{file}".to_owned()];
	loose.file_limit = Some(1);
	let permit = Semaphore::new(1);
	let step = SteadyStep::default();
	let subject_list = [file(b"a.sh"), file(b"b.sh")];
	let env_list = strict.env_list();
	let (root, scratch, command) = (strict.root(), strict.path("scratch"), strict.command());
	let request = CommandRequest {
		check: &strict.check,
		command: &command,
		env_list: &env_list,
		permit: &permit,
		permit_count: 1,
		progress: &|_| {},
		project_file: &ProjectFile::new(Vec::new),
		root: &root,
		scratch: &scratch,
		settled: &|_| {},
		step: &step,
		subject_list: &subject_list,
	};
	let loose_request = CommandRequest {
		command: &loose,
		..request
	};
	let (refused, passed): (Judgment, Judgment) =
		block_on(join(judge_command(&request), judge_command(&loose_request)));
	assert_eq!(failed_list(&refused), [Subject::File("a.sh".into())]);
	assert_eq!(refused.passed_list, [Subject::File("b.sh".into())]);
	assert_eq!(passed.passed_list, subject_list);
	assert!(passed.passed());
}
