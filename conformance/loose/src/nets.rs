//! Functions of another crate for every type that has a trait of its own. The mark says for which of Blood's types.

#[cfg_attr(blood, blood::expose)]
pub type Net<N, E> = plainlib::Net<N, E>;
#[cfg_attr(blood, blood::expose(methods = [new, add]))]
pub type Names<N> = plainlib::Net<N, String>;

#[cfg_attr(blood, blood::expose(with = [count(G = &Net), count(G = &Names)]))]
pub use plainlib::count;
#[cfg_attr(blood, blood::expose(with = [way(G = &Net)]))]
pub use plainlib::way;
