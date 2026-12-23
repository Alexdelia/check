use std::path::Path;

use hook::push_update_list;

use crate::git_sandbox::GitSandbox;

const GONE: &str = "/nix/store/gone/bin/check";
const ZERO: &str = "0000000000000000000000000000000000000000";

fn sandbox_with_2_commits() -> GitSandbox {
	let sandbox = GitSandbox::new();
	let _check = sandbox.put_check_on_path();
	let worktree = sandbox.worktree();
	assert!(sandbox.commit(&worktree).passed());
	assert!(sandbox.commit(&worktree).passed());
	drop(sandbox.git_passed(&sandbox.path(""), &["init", "--quiet", "--bare", "remote"]));
	sandbox.install(Path::new(GONE));
	sandbox
}

fn push(sandbox: &GitSandbox, ref_list: &[&str]) -> bool {
	let remote = sandbox.path("remote");
	let command = ["push", "--quiet", remote.to_str().unwrap()];
	sandbox
		.git(&sandbox.worktree(), &[&command[..], ref_list].concat())
		.passed()
}

#[test]
fn push_of_2_refs_reaches_check_intact() {
	let sandbox = sandbox_with_2_commits();
	assert!(push(&sandbox, &["main", "HEAD~1:refs/heads/other"]));
	let id = |name: &str| sandbox.git_passed(&sandbox.worktree(), &["rev-parse", name]);
	let (last, first) = (id("main"), id("main~1"));
	let stdin = sandbox.record("pre-push.stdin").unwrap();
	assert_eq!(
		stdin,
		format!(
			"refs/heads/main {last} refs/heads/main {ZERO}\nHEAD~1 {first} refs/heads/other {ZERO}\n"
		)
	);
	let update_list = push_update_list(stdin.as_bytes()).unwrap();
	assert_eq!(update_list.len(), 2);
	assert_eq!(update_list[1].local_ref, "HEAD~1");
	assert_eq!(update_list[1].local_id, first);
	assert!(update_list.iter().all(hook::PushUpdate::is_new));
	let remote = sandbox.path("remote").display().to_string();
	let argument = sandbox.record("pre-push.argument").unwrap();
	assert!(
		argument.ends_with(&format!("hook\nrun\npre-push\n--\n{remote}\n{remote}\n")),
		"{argument}"
	);
}

#[test]
fn push_with_nothing_new_is_an_empty_list() {
	let sandbox = sandbox_with_2_commits();
	assert!(push(&sandbox, &["--no-verify", "main"]));
	assert!(push(&sandbox, &["main"]));
	let stdin = sandbox.record("pre-push.stdin").unwrap();
	assert_eq!(push_update_list(stdin.as_bytes()).unwrap(), []);
}

#[test]
fn deletion_is_read() {
	let sandbox = sandbox_with_2_commits();
	assert!(push(&sandbox, &["--no-verify", "main:other"]));
	assert!(push(&sandbox, &[":refs/heads/other"]));
	let stdin = sandbox.record("pre-push.stdin").unwrap();
	let update_list = push_update_list(stdin.as_bytes()).unwrap();
	assert_eq!(update_list.len(), 1);
	assert!(update_list[0].is_deletion());
	assert!(!update_list[0].is_new());
	assert_eq!(update_list[0].local_ref, "(delete)");
}
