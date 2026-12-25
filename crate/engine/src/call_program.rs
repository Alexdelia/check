use capture::Call;
use proc::Program;

const EXIT_CODE_LIMIT: i32 = 255;
const OUTPUT_LIMIT: u64 = 64 * 1024 * 1024;

pub(crate) fn call_program(call: &Call) -> Program {
	let argv = call.argv();
	let program = argv.first().copied().unwrap_or_default();
	let base = Program::new(program, call.directory())
		.arg_list(argv.iter().skip(1))
		.capture_quiet(OUTPUT_LIMIT)
		.accept_exit_range(0_i32..=EXIT_CODE_LIMIT)
		.stdin_bytes(call.stdin());
	let scoped = if call.inherits_env() {
		base
	} else {
		base.env_clear()
	};
	call.env_list()
		.iter()
		.fold(scoped, |known, entry| match &entry.value {
			Some(value) => known.secret_env(&entry.name, value),
			None => known.env_remove(&entry.name),
		})
}
