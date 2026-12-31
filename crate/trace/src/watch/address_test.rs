use crate::watch::address::Address;

fn address(family: u16, rest: &[u8]) -> Address {
	Address::of(&[family.to_le_bytes().as_slice(), rest].concat())
}

#[test]
fn name_of_a_socket_is_read_as_the_kernel_reads_it() {
	assert_eq!(address(1, b""), Address::Local);
	assert_eq!(address(1, b"a/b\0rest"), Address::File(b"a/b".to_vec()));
	assert_eq!(address(1, b"a/b"), Address::File(b"a/b".to_vec()));
	assert_eq!(address(1, b"\0name"), Address::Abstract(b"@name".to_vec()));
}

#[test]
fn address_of_the_network_is_named_with_its_port() {
	assert_eq!(
		address(2, &[0, 80, 127, 0, 0, 1, 0, 0]),
		Address::Internet("127.0.0.1:80".to_owned())
	);
	let mut six = vec![1, 187, 0, 0, 0, 0];
	six.extend([0; 15]);
	six.push(1);
	assert_eq!(address(10, &six), Address::Internet("[::1]:443".to_owned()));
	assert_eq!(
		address(40, &[]),
		Address::Internet("address family 40".to_owned())
	);
	assert_eq!(
		address(2, &[0]),
		Address::Internet("address family 2".to_owned())
	);
}

#[test]
fn kernel_itself_and_a_cut_address_are_no_service() {
	for family in [0, 16, 38] {
		assert_eq!(address(family, &[0; 12]), Address::Local);
	}
	assert_eq!(Address::of(&[1]), Address::Local);
}
