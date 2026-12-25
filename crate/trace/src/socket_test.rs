use std::path::PathBuf;

use crate::Access;
use crate::Unseen;
use crate::test_support::{access_list, read};

fn unseen_list(line_list: &[&str]) -> Vec<Unseen> {
	let text: Vec<String> = line_list
		.iter()
		.map(|line| {
			format!(
				"1 {line}
"
			)
		})
		.collect();
	read(&text.concat()).unseen_list
}

fn daemon(name: &str) -> Unseen {
	Unseen::Daemon(PathBuf::from(name))
}

fn network(address: &str) -> Unseen {
	Unseen::Network(address.to_owned())
}

#[test]
fn internet_address_is_named_even_when_it_does_not_answer() {
	let list = unseen_list(&[
		r#"connect(3<socket:[1]>, {sa_family=AF_INET, sin_port=htons(9), sin_addr=inet_addr("127.0.0.1")}, 16) = -1 ECONNREFUSED (Connection refused)"#,
		r#"connect(8<socket:[2]>, {sa_family=AF_INET6, sin6_port=htons(443), sin6_flowinfo=htonl(0), inet_pton(AF_INET6, "::1", &sin6_addr), sin6_scope_id=0}, 28) = 0"#,
		r#"connect(8<socket:[2]>, {sa_family=AF_INET6, sin6_port=htons(443), sin6_flowinfo=htonl(0), inet_pton(AF_INET6, "::1", &sin6_addr), sin6_scope_id=0}, 28) = 0"#,
	]);
	assert_eq!(list, [network("127.0.0.1:9"), network("[::1]:443")]);
}

#[test]
fn unknown_address_is_named_as_it_is() {
	assert_eq!(
		unseen_list(&["connect(3<socket:[1]>, {sa_family=AF_VSOCK, svm_cid=2}, 16) = 0"]),
		[network("{sa_family=AF_VSOCK, svm_cid=2}")]
	);
	assert_eq!(
		unseen_list(&["connect(3<socket:[1]>, {sa_family=AF_INET, sin_port}, 16) = 0"]),
		[network("{sa_family=AF_INET, sin_port}")]
	);
	assert_eq!(
		unseen_list(&["connect(3<socket:[1]>, {sa_family=AF_INET6, sin6_port}, 28) = 0"]),
		[network("{sa_family=AF_INET6, sin6_port}")]
	);
}

#[test]
fn local_kernel_socket_is_harmless() {
	assert_eq!(
		unseen_list(&[
			"connect(3<socket:[1]>, {sa_family=AF_UNSPEC, sa_data=\"\"}, 16) = 0",
			"connect(3<socket:[1]>, {sa_family=AF_NETLINK, nl_pid=0, nl_groups=00000000}, 12) = 0",
			"connect(3<socket:[1]>, 0x7ffe, 16) = 0",
			"bind(3<socket:[1]>, {sa_family=AF_INET, sin_port=htons(0), sin_addr=inet_addr(\"127.0.0.1\")}, 16) = 0",
		]),
		[]
	);
}

#[test]
fn daemon_is_reported_and_name_service_is_not() {
	assert_eq!(
		unseen_list(&[
			r#"connect(12<socket:[1]>, {sa_family=AF_UNIX, sun_path="/nix/var/nix/daemon-socket/socket"}, 110) = 0"#,
			r#"connect(12<socket:[1]>, {sa_family=AF_UNIX, sun_path="agent"}, 110) = -1 ECONNREFUSED (Connection refused)"#,
			r#"connect(12<socket:[1]>, {sa_family=AF_UNIX, sun_path=@"hidden name"}, 110) = 0"#,
			r#"connect(3<socket:[1]>, {sa_family=AF_UNIX, sun_path="/var/run/nscd/socket"}, 110) = 0"#,
			r#"connect(3<socket:[1]>, {sa_family=AF_UNIX, sun_path="/dev/log"}, 110) = 0"#,
		]),
		[
			daemon("/nix/var/nix/daemon-socket/socket"),
			daemon("/work/agent"),
			daemon("@hidden name"),
		]
	);
}

#[test]
fn missing_socket_is_an_absent_file() {
	let text = "1 connect(7<socket:[1]>, {sa_family=AF_UNIX, sun_path=\"no\"}, 15) = -1 ENOENT (No such file or directory)\n";
	assert_eq!(read(text).unseen_list, []);
	assert_eq!(access_list(text), [("/work/no".to_owned(), Access::Absent)]);
}

#[test]
fn socket_of_the_run_itself_is_not_unseen_work() {
	assert_eq!(
		unseen_list(&[
			r#"bind(3<socket:[1]>, {sa_family=AF_UNIX, sun_path="own"}, 7) = 0"#,
			r#"connect(4<socket:[2]>, {sa_family=AF_UNIX, sun_path="own"}, 7) = 0"#,
			r#"bind(5<socket:[3]>, {sa_family=AF_UNIX, sun_path=@"own"}, 7) = 0"#,
			r#"connect(6<socket:[4]>, {sa_family=AF_UNIX, sun_path=@"own"}, 7) = 0"#,
			"bind(6<socket:[5]>, {sa_family=AF_UNIX}, 2) = 0",
		]),
		[]
	);
	assert_eq!(
		unseen_list(&[
			r#"bind(3<socket:[1]>, {sa_family=AF_UNIX, sun_path="other"}, 7) = -1 EADDRINUSE (Address already in use)"#,
			r#"connect(4<socket:[2]>, {sa_family=AF_UNIX, sun_path="other"}, 7) = 0"#,
		]),
		[daemon("/work/other")]
	);
}

#[test]
fn ring_that_was_set_up_hides_work() {
	assert_eq!(
		unseen_list(&["io_uring_setup(8, {flags=0}) = 3<anon_inode:[io_uring]>"]),
		[Unseen::AsyncRing]
	);
	assert_eq!(
		unseen_list(&["io_uring_setup(8, {flags=0}) = -1 ENOSYS (Function not implemented)"]),
		[]
	);
}

#[test]
fn message_sent_without_a_connection_is_named() {
	assert_eq!(
		unseen_list(&[
			r#"sendto(3<socket:[1]>, "long"..., 5000, 0, {sa_family=AF_INET, sin_port=htons(53), sin_addr=inet_addr("127.0.0.1")}, 16) = 5000"#,
			r#"sendmsg(3<socket:[1]>, {msg_name={sa_family=AF_INET, sin_port=htons(54), sin_addr=inet_addr("127.0.0.1")}, msg_namelen=16, msg_iov=[{iov_base="a", iov_len=1}], msg_iovlen=1}, 0) = 1"#,
			r#"sendmmsg(3<socket:[1]>, [{msg_hdr={msg_name={sa_family=AF_INET, sin_port=htons(55), sin_addr=inet_addr("127.0.0.1")}}, msg_len=1}], 1, 0) = 1"#,
			r#"sendto(3<socket:[1]>, "a", 1, MSG_NOSIGNAL, NULL, 0) = 1"#,
		]),
		[
			network("127.0.0.1:53"),
			network("127.0.0.1:54"),
			network("127.0.0.1:55"),
		]
	);
}
