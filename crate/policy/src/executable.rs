use crate::violation::Violation;

const SHEBANG: &[u8] = b"#!";
const ATTRIBUTE: &[u8] = b"#![";

pub(crate) fn judge(content: &[u8], is_executable: bool, shebang: bool) -> Vec<Violation> {
	let starts_program = content.starts_with(SHEBANG) && !content.starts_with(ATTRIBUTE);
	let message = if is_executable && !starts_program {
		"executable, but its first line names no program with `#!`: add it, or `chmod -x`"
	} else if shebang && starts_program && !is_executable {
		"its first line names a program, but it is not executable: `chmod +x`"
	} else {
		return Vec::new();
	};
	vec![Violation::on_line(1, message)]
}
