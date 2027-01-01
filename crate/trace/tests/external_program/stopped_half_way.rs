use trace::Access;

use crate::program::example;
use crate::project::Project;

const KILL_THE_WATCHER: &str = r#"
"$1" bash -c '
	bash -c "echo \$\$ >child; while [ -e input ] && ((SECONDS < 60)); do :; done" &
	echo $$ >command
	while [ -e input ] && ((SECONDS < 60)); do :; done
' &
watcher=$!
until [ -s child ] && [ -s command ] || ((SECONDS >= 30)); do sleep 0.01; done
kill -9 "$watcher"
for name in child command; do
	read -r process <"$name"
	while [ -e "/proc/$process" ] && [[ $(<"/proc/$process/stat") != *") Z "* ]]; do
		((SECONDS < 30)) || exit 1
		sleep 0.01
	done
done 2>/dev/null
"#;

const KILL_THE_WATCHER_OF_A_LOOKER: &str = r#"
"$1" bash -c '
	setsid bash -c "echo \$\$ >daemon; exec sleep 30" &
	while ((SECONDS < 30)); do
		if [ -e input ]; then echo there; else echo gone; fi >>seen
	done
' &
watcher=$!
until [ -s seen ] && [ -s daemon ]; do
	((SECONDS < 30)) || exit 1
	sleep 0.01
done
kill -9 "$watcher"
read -r daemon <daemon
while [ -e "/proc/$daemon" ] && [[ $(<"/proc/$daemon/stat") != *") Z "* ]]; do
	((SECONDS < 30)) || exit 1
	sleep 0.01
done 2>/dev/null
before=$(wc -l <seen)
sleep 0.1
[ "$before" = "$(wc -l <seen)" ] && ! grep -q gone seen
"#;

#[test]
fn command_ends_when_its_watcher_is_killed() {
	let project = Project::with_tracer();
	project.write("input", "good\n");
	let watcher = example("watch").display().to_string();
	assert!(
		project
			.run_shell(&["-c", KILL_THE_WATCHER, "shell", &watcher])
			.passed()
	);
}

#[test]
fn command_stopped_by_a_signal_has_a_whole_trace() {
	let project = Project::with_supervisor();
	project.write("input", "good\n");
	for signal in ["INT", "KILL", "TERM"] {
		let script = format!(
			"trap - INT; while read -r line <input && ((SECONDS < 30)); do :; done & read -r line <input; kill -9 $!; kill -{signal} $$; sleep 60"
		);
		assert!(!project.watched(&["-c", &script]).passed(), "{signal}");
		let trace = project.read_trace().unwrap();
		assert_eq!(trace.unseen_list, [], "{signal}");
		let access = trace.access_map.get(&project.path("input"));
		assert_eq!(access, Some(&Access::Read), "{signal}");
	}
}

#[test]
fn file_never_looks_absent_because_the_watcher_was_killed() {
	let project = Project::with_tracer();
	project.write("input", "good\n");
	let watcher = example("watch").display().to_string();
	let script = ["-c", KILL_THE_WATCHER_OF_A_LOOKER, "shell", &watcher];
	let captured = project.run_shell(&script);
	assert!(captured.passed(), "{captured:?}");
}
