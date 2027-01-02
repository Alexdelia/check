use crate::Policy::PrivateKey;
use crate::test_support::{assert_accepted, assert_refused, report, unmasked};

#[test]
fn private_key_refuses_every_header() {
	assert_refused(
		&PrivateKey,
		"a",
		&[
			"-----BEGIN PRIVATE~ KEY-----\n",
			"-----BEGIN RSA PRIVATE~ KEY-----\n",
			"-----BEGIN DSA PRIVATE~ KEY-----\n",
			"-----BEGIN EC PRIVATE~ KEY-----\n",
			"-----BEGIN ENCRYPTED PRIVATE~ KEY-----\n",
			"-----BEGIN OPENSSH PRIVATE~ KEY-----\n",
			"-----BEGIN TSS2 PRIVATE~ KEY-----\n",
			"---- BEGIN SSH2 ENCRYPTED PRIVATE~ KEY ----\n",
			"-----BEGIN PGP PRIVATE~ KEY BLOCK-----\n",
			"-----BEGIN Open~VPN Static key V1-----\n",
			"PuTTY~-User-Key-File-2: ssh-rsa\n",
			"PuTTY~-User-Key-File-3: ssh-ed25519\n",
		]
		.map(unmasked),
	);
}

#[test]
fn private_key_accepts_a_public_key_or_a_mention() {
	assert_accepted(
		&PrivateKey,
		"a",
		&[
			"-----BEGIN PUBLIC KEY-----\n",
			"-----BEGIN CERTIFICATE-----\n",
			"-----BEGIN PGP PUBLIC KEY BLOCK-----\n",
			"-----END PRIVATE~ KEY-----\n",
			"the PRIVATE~ KEY\n",
			"BEGIN PRIVATE~ KEY\n",
			"BEGIN PRIVATE~ KEY-----\n",
			"-----BEGIN PRIVATE~ KEY\n",
			"-----BEGIN\nPRIVATE~ KEY-----\n",
			"PuTTY~-User-Key-File-\n",
			"PuTTY~-User-Key-File-x\n",
			"-----END Open~VPN Static key V1-----\n",
		]
		.map(unmasked),
	);
}

#[test]
fn private_key_points_at_the_header_inside_a_line() {
	assert_eq!(
		report(
			&PrivateKey,
			"a.json",
			unmasked("{\n\"key\": \"-----BEGIN RSA PRIVATE~ KEY-----\\nabc\"}\n")
		),
		["2:9: private key"]
	);
	assert_eq!(
		report(
			&PrivateKey,
			"a.ppk",
			unmasked(" PuTTY~-User-Key-File-2: a\n")
		),
		["1:2: private key"]
	);
}
