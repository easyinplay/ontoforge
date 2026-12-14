use std::{error::Error, future::Future, net::IpAddr};

use jsonwebtoken::Algorithm;
use ontoforge_auth::console_discovery::{
    AdmittedMetadata, ClientAuthMethod, DiscoveryPolicy, DiscoveryTransportError, PinnedDiscovery,
};

const ISSUER: &str = "https://idp.example:8443/tenant";

fn policy(issuer: &str) -> DiscoveryPolicy {
    DiscoveryPolicy::new(
        issuer,
        "https://idp.example/keys",
        &[],
        &[Algorithm::RS256],
        ClientAuthMethod::Basic,
        false,
    )
    .unwrap()
}

fn ip(value: &str) -> IpAddr {
    value.parse().unwrap()
}

// Check the public async seam without polling it or opening a connection.
fn check_fetch(_: impl Future<Output = Result<AdmittedMetadata, DiscoveryTransportError>>) {}

#[test]
fn pins_one_explicitly_approved_address_including_private_ips() {
    let policy = policy(ISSUER);
    let private = ip("10.0.0.7");
    let other = ip("192.0.2.8");
    assert!(policy.pin(private, &[]).is_err());
    assert!(policy.pin(private, &[other]).is_err());
    let pinned: PinnedDiscovery<'_> = policy.pin(private, &[other, private]).unwrap();
    assert_eq!(
        policy.discovery_url().as_str(),
        "https://idp.example:8443/tenant/.well-known/openid-configuration"
    );
    check_fetch(pinned.fetch());
}

#[test]
fn forbidden_addresses_cannot_be_approved_even_when_mapped() {
    let policy = policy(ISSUER);
    for value in [
        "0.0.0.0",
        "::",
        "224.0.0.1",
        "ff02::1",
        "255.255.255.255",
        "::ffff:0.0.0.0",
        "::ffff:224.0.0.1",
        "::ffff:255.255.255.255",
    ] {
        let address = ip(value);
        assert!(policy.pin(address, &[address]).is_err(), "{value}");
    }
}

#[test]
fn mapped_ipv6_and_ipv4_are_distinct_for_approval_and_literal_matching() {
    let dns = policy(ISSUER);
    let ipv4 = ip("192.0.2.8");
    let mapped = ip("::ffff:192.0.2.8");
    assert!(dns.pin(ipv4, &[mapped]).is_err());
    assert!(dns.pin(mapped, &[ipv4]).is_err());
    assert!(dns.pin(mapped, &[mapped]).is_ok());

    let v4_literal = policy("https://192.0.2.8/tenant");
    assert!(v4_literal.pin(mapped, &[mapped]).is_err());
    assert!(v4_literal.pin(ipv4, &[ipv4]).is_ok());
    let mapped_literal = policy("https://[::ffff:192.0.2.8]/tenant");
    assert!(mapped_literal.pin(ipv4, &[ipv4]).is_err());
    assert!(mapped_literal.pin(mapped, &[mapped]).is_ok());
}

#[test]
fn rejects_unpinned_literals_and_port_zero() {
    let literal = policy("https://[2001:db8::8]:9443/tenant");
    let correct = ip("2001:db8::8");
    let different = ip("2001:db8::9");
    assert!(literal.pin(correct, &[]).is_err());
    assert!(literal.pin(different, &[different]).is_err());
    assert!(literal.pin(correct, &[correct]).is_ok());
    assert_eq!(literal.discovery_url().port_or_known_default(), Some(9443));

    let dns_port_zero = policy("https://idp.example:0/tenant");
    assert!(dns_port_zero.pin(correct, &[correct]).is_err());
    let literal_port_zero = policy("https://[2001:db8::8]:0/tenant");
    assert!(literal_port_zero.pin(correct, &[correct]).is_err());
}

#[test]
fn pin_debug_and_errors_hide_issuer_and_destination() {
    let policy = policy(ISSUER);
    let address = ip("192.0.2.8");
    let pinned = policy.pin(address, &[address]).unwrap();
    let error = policy.pin(address, &[]).unwrap_err();
    for formatted in [
        format!("{pinned:?}"),
        format!("{pinned:#?}"),
        format!("{error:?}"),
        format!("{error:#?}"),
        error.to_string(),
    ] {
        for value in ["idp.example", "8443", "tenant", "192.0.2.8"] {
            assert!(!formatted.contains(value));
        }
    }
    assert!(error.source().is_none());
}
