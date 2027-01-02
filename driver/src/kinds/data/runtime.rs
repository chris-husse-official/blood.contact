//! What is pasted into the crate.

/// A box in a stream: see [`crate::parcel`].
pub const BOXED: &str = r#"
        impl<T: Data> Data for Box<T> {
            fn put(&self, to: &mut Parcel) {
                T::put(self, to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                Box::new(T::get(from))
            }
            const MOVES: bool = T::MOVES;
            fn give(self, to: &mut Parcel) {
                T::give(*self, to);
            }
        }
"#;

/// Lists in a stream.
pub const LISTS: &str = r#"
        impl<T: Data> Data for Vec<T> {
            fn put(&self, to: &mut Parcel) {
                to.all(self);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                T::get_all(from)
            }
            const MOVES: bool = T::MOVES;
            fn give(self, to: &mut Parcel) {
                if !T::MOVES {
                    return self.put(to);
                }
                to.word(self.len() as u64);
                self.into_iter().for_each(|one| one.give(to));
            }
        }

        impl<T: Data> Data for Box<[T]> {
            fn put(&self, to: &mut Parcel) {
                to.all(self);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                T::get_all(from).into()
            }
            const MOVES: bool = T::MOVES;
            fn give(self, to: &mut Parcel) {
                Vec::from(self).give(to);
            }
        }

        impl Data for Box<str> {
            fn put(&self, to: &mut Parcel) {
                to.text(self);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                from.text().into()
            }
        }

        impl<T: Data> Data for VecDeque<T> {
            fn put(&self, to: &mut Parcel) {
                to.word(self.len() as u64);
                self.iter().for_each(|one| one.put(to));
            }
            fn get(from: &mut Reader<'_>) -> Self {
                from.each().into()
            }
            const MOVES: bool = T::MOVES;
            fn give(self, to: &mut Parcel) {
                Vec::from(self).give(to);
            }
        }
"#;

/// What a result borrows, of which Blood gets a copy. It is written from where it is.
pub const LENT: &str = r#"
        pub struct Lent<'a, T: ?Sized>(pub &'a T);

        impl<T: Data> Data for Lent<'_, T> {
            fn put(&self, to: &mut Parcel) {
                self.0.put(to);
            }
            fn get(_: &mut Reader<'_>) -> Self {
                rt::unreachable!("only a result")
            }
        }

        impl<T: Data> Data for Lent<'_, [T]> {
            fn put(&self, to: &mut Parcel) {
                to.all(self.0);
            }
            fn get(_: &mut Reader<'_>) -> Self {
                rt::unreachable!("only a result")
            }
        }
"#;

/// Maps and sets in a stream.
pub const MAPS: &str = r#"
        /// Writes the entries of a map, whose number is only known at the end for some.
        fn put_entries<'a, K: Data + 'a, V: Data + 'a>(
            entries: impl Iterator<Item = (&'a K, &'a V)>,
            to: &mut Parcel,
        ) {
            let (at, mut len) = (to.words.len(), 0);
            to.word(0);
            for (key, value) in entries {
                key.put(to);
                value.put(to);
                len += 1;
            }
            to.words[at] = MaybeUninit::new(len);
        }

        /// The same for one that gives its values away.
        fn give_entries<K: Data, V: Data, M: Data + IntoIterator<Item = (K, V)>>(map: M, to: &mut Parcel) {
            if !V::MOVES {
                return map.put(to);
            }
            let (at, mut len) = (to.words.len(), 0);
            to.word(0);
            for (key, value) in map {
                key.give(to);
                value.give(to);
                len += 1;
            }
            to.words[at] = MaybeUninit::new(len);
        }

        /// Rust may take two keys for the same one that Blood does not.
        fn all_different(kept: usize, len: u64) {
            if kept as u64 != len {
                rt::panic!("{} of {len} keys from Blood are equal to another one in Rust", len - kept as u64);
            }
        }

        fn count(entries: impl Iterator) -> usize {
            match entries.size_hint() {
                (least, Some(most)) if least == most => least,
                _ => entries.count(),
            }
        }

        fn get_entries<K: Data, V: Data, M: FromIterator<(K, V)>>(from: &mut Reader<'_>) -> M
        where
            for<'a> &'a M: IntoIterator<Item = (&'a K, &'a V)>,
        {
            let len = from.word();
            let map: M = (0..len).map(|_| (K::get(from), V::get(from))).collect();
            all_different(count((&map).into_iter()), len);
            map
        }

        fn put_elements<'a, T: Data + 'a>(len: usize, set: impl Iterator<Item = &'a T>, to: &mut Parcel) {
            to.word(len as u64);
            set.for_each(|one| one.put(to));
        }

        /// Each hasher of a map or a set has an implementation, those without `Default` too.
        trait Hashes: BuildHasher + 'static {
            fn made() -> Self;
        }

        impl<K: Data + Eq + Hash, V: Data, S: Hashes> Data for HashMap<K, V, S> {
            fn put(&self, to: &mut Parcel) {
                put_entries(self.iter(), to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                let len = from.word();
                let mut map = Self::with_hasher(S::made());
                map.extend((0..len).map(|_| (K::get(from), V::get(from))));
                all_different(map.len(), len);
                map
            }
            const MOVES: bool = V::MOVES;
            fn give(self, to: &mut Parcel) {
                give_entries(self, to);
            }
        }

        impl<K: Data + Ord, V: Data> Data for BTreeMap<K, V> {
            fn put(&self, to: &mut Parcel) {
                put_entries(self.iter(), to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                get_entries::<K, V, Self>(from)
            }
            const MOVES: bool = V::MOVES;
            fn give(self, to: &mut Parcel) {
                give_entries(self, to);
            }
        }

        impl<T: Data + Eq + Hash, S: Hashes> Data for HashSet<T, S> {
            fn put(&self, to: &mut Parcel) {
                put_elements(self.len(), self.iter(), to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                let len = from.word();
                let mut set = Self::with_hasher(S::made());
                set.extend((0..len).map(|_| T::get(from)));
                all_different(set.len(), len);
                set
            }
        }

        impl<T: Data + Ord> Data for BTreeSet<T> {
            fn put(&self, to: &mut Parcel) {
                put_elements(self.len(), self.iter(), to);
            }
            fn get(from: &mut Reader<'_>) -> Self {
                let len = from.word();
                let set: Self = (0..len).map(|_| T::get(from)).collect();
                all_different(set.len(), len);
                set
            }
        }
"#;
