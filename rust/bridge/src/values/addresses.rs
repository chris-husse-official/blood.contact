//! Addresses on the net are `std.sys.IpAddr`, `Ipv4Addr`, `Ipv6Addr` and `SocketAddr`.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

super::everywhere! { IpAddr: ip ip_maybe ip_pair ip_all ip_lent ip_asked ip_kept ip_awaited IpHolder ip_held ip_changed }
super::everywhere! { Ipv4Addr: ip4 ip4_maybe ip4_pair ip4_all ip4_lent ip4_asked ip4_kept ip4_awaited Ip4Holder ip4_held ip4_changed }
super::everywhere! { Ipv6Addr: ip6 ip6_maybe ip6_pair ip6_all ip6_lent ip6_asked ip6_kept ip6_awaited Ip6Holder ip6_held ip6_changed }
super::everywhere! { SocketAddr: sock sock_maybe sock_pair sock_all sock_lent sock_asked sock_kept sock_awaited SockHolder sock_held sock_changed }

#[cfg_attr(blood, blood::visible)]
pub fn ip_texts(a: IpAddr, b: Ipv4Addr, c: Ipv6Addr, d: SocketAddr) -> Vec<String> {
    vec![a.to_string(), b.to_string(), c.to_string(), d.to_string()]
}

#[cfg_attr(blood, blood::visible)]
pub fn ip_parse(text: &str) -> Option<SocketAddr> {
    text.parse().ok()
}

#[cfg_attr(blood, blood::visible)]
pub fn ip_set(all: Vec<IpAddr>) -> BTreeSet<IpAddr> {
    all.into_iter().collect()
}
