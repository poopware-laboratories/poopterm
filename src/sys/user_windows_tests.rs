//! The Windows host name: the DNS one, not the NetBIOS `%COMPUTERNAME%`.
#[test]
fn the_windows_host_name_is_the_dns_one() {
	let name = super::hostname().expect("this machine has a host name");
	assert!(!name.is_empty());
	if let Ok(netbios) = std::env::var("COMPUTERNAME") {
		// The DNS name starts with the NetBIOS name where the latter was
		// not cut at 15 characters, and may continue past it.
		let head = &netbios[..netbios.len().min(15)];
		assert!(
			name
				.to_ascii_lowercase()
				.starts_with(&head.to_ascii_lowercase()),
			"{name} vs {netbios}"
		);
	}
}

#[test]
fn the_host_name_is_stable_and_carries_no_terminator() {
	let name = super::hostname().expect("this machine has a host name");
	assert_eq!(super::hostname().as_deref(), Some(name.as_str()));
	assert!(!name.contains('\0'), "{name:?}");
}
