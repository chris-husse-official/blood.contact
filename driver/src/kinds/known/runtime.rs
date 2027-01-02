//! What is pasted into the crate: for each of these types the words of a value, and the value of some words, if it is one.

pub const SOURCE: &str = r#"
    mod known {
        use super::rt;
        use self::rt::prelude::rust_2021::*;
        use self::rt::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
        use self::rt::time::{Duration, Instant, SystemTime};

        /// Blood counts nanoseconds in an `i64`, which are 292 years.
        fn nanoseconds(of: &Duration) -> i64 {
            rt::cmp::Ord::min(of.as_nanos(), i64::MAX as u128) as i64
        }

        pub fn duration_words(of: &Duration) -> [u64; 1] {
            [nanoseconds(of) as u64]
        }

        /// No time is left where Blood's is negative, as in `end - now`.
        pub fn duration_of([nanoseconds]: [u64; 1]) -> Option<Duration> {
            Some(Duration::from_nanos(rt::cmp::Ord::max(nanoseconds as i64, 0) as u64))
        }

        pub fn system_time_words(of: &SystemTime) -> [u64; 1] {
            let since = match of.duration_since(SystemTime::UNIX_EPOCH) {
                Ok(after) => nanoseconds(&after),
                Err(before) => -nanoseconds(&before.duration()),
            };
            [since as u64]
        }

        pub fn system_time_of([nanoseconds]: [u64; 1]) -> Option<SystemTime> {
            let since = nanoseconds as i64;
            let distance = Duration::from_nanos(since.unsigned_abs());
            if since < 0 {
                SystemTime::UNIX_EPOCH.checked_sub(distance)
            } else {
                SystemTime::UNIX_EPOCH.checked_add(distance)
            }
        }

        /// The time at which the clock reads 0, which Rust does not tell. Blood reads the same clock and has the number. It
        /// is found from the lowest `Instant` there is: that is 0 where they count from there, and 2^63 seconds before it
        /// where the seconds have a sign.
        fn zero() -> Instant {
            static ZERO: rt::sync::OnceLock<Instant> = rt::sync::OnceLock::new();
            *ZERO.get_or_init(|| {
                let now = Instant::now();
                let mut back = Duration::ZERO;
                let seconds = (0..64).rev().map(|bit| Duration::from_secs(1 << bit));
                for step in seconds.chain((0..30).rev().map(|bit| Duration::from_nanos(1 << bit))) {
                    if let Some(further) = back.checked_add(step) {
                        if now.checked_sub(further).is_some() {
                            back = further;
                        }
                    }
                }
                let has_sign = back.as_secs() >= 1 << 62;
                now - back + Duration::from_secs(if has_sign { 1 << 63 } else { 0 })
            })
        }

        pub fn instant_words(of: &Instant) -> [u64; 1] {
            [rt::cmp::Ord::min(of.saturating_duration_since(zero()).as_nanos(), u64::MAX as u128) as u64]
        }

        pub fn instant_of([nanoseconds]: [u64; 1]) -> Option<Instant> {
            zero().checked_add(Duration::from_nanos(nanoseconds))
        }

        pub fn u128_words(of: &u128) -> [u64; 2] {
            [*of as u64, (*of >> 64) as u64]
        }

        pub fn u128_of([low, high]: [u64; 2]) -> Option<u128> {
            Some((high as u128) << 64 | low as u128)
        }

        pub fn i128_words(of: &i128) -> [u64; 2] {
            u128_words(&(*of as u128))
        }

        pub fn i128_of(words: [u64; 2]) -> Option<i128> {
            u128_of(words).map(|bits| bits as i128)
        }

        pub fn ipv4_words(of: &Ipv4Addr) -> [u64; 1] {
            [u32::from(*of) as u64]
        }

        pub fn ipv4_of([bits]: [u64; 1]) -> Option<Ipv4Addr> {
            Some(Ipv4Addr::from(bits as u32))
        }

        pub fn ipv6_words(of: &Ipv6Addr) -> [u64; 2] {
            u128_words(&u128::from(*of))
        }

        pub fn ipv6_of(words: [u64; 2]) -> Option<Ipv6Addr> {
            u128_of(words).map(Ipv6Addr::from)
        }

        /// 4 or 6, and the address as two words.
        pub fn ip_words(of: &IpAddr) -> [u64; 3] {
            match of {
                IpAddr::V4(of) => [4, u32::from(*of) as u64, 0],
                IpAddr::V6(of) => {
                    let [low, high] = ipv6_words(of);
                    [6, low, high]
                }
            }
        }

        pub fn ip_of([version, low, high]: [u64; 3]) -> Option<IpAddr> {
            match version {
                4 => ipv4_of([low]).map(IpAddr::V4),
                6 => ipv6_of([low, high]).map(IpAddr::V6),
                _ => None,
            }
        }

        /// The same, with the port from bit 8 of the first word on and the scope from bit 32 on. Blood has no flow label.
        pub fn socket_address_words(of: &SocketAddr) -> [u64; 3] {
            let [version, low, high] = ip_words(&of.ip());
            let scope = match of {
                SocketAddr::V4(_) => 0,
                SocketAddr::V6(of) => of.scope_id(),
            };
            [version | (of.port() as u64) << 8 | (scope as u64) << 32, low, high]
        }

        pub fn socket_address_of([first, low, high]: [u64; 3]) -> Option<SocketAddr> {
            let port = (first >> 8) as u16;
            Some(match ip_of([first & 0xff, low, high])? {
                IpAddr::V4(ip) => SocketAddr::V4(SocketAddrV4::new(ip, port)),
                IpAddr::V6(ip) => SocketAddr::V6(SocketAddrV6::new(ip, port, 0, (first >> 32) as u32)),
            })
        }
    }
"#;
