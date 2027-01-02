//! Blood's values in the format of `borsh`: numbers as their bytes, a length before each list and text, and the fields of a
//! struct in their order. serde says what is in a value, and this writes and reads it.

use borsh::io::{Error, ErrorKind, Read, Result, Write};
use borsh::{BorshDeserialize, BorshSerialize};
use serde::de::{self, DeserializeOwned, DeserializeSeed, IntoDeserializer, Visitor};
use serde::ser::{self, Serialize};
use std::fmt::Display;

#[cfg_attr(blood, blood::visible)]
pub fn to_borsh<T: BorshSerialize>(value: &T) -> Result<Vec<u8>> {
    borsh::to_vec(value)
}

#[cfg_attr(blood, blood::visible)]
pub fn from_borsh<T: BorshDeserialize>(data: &[u8]) -> Result<T> {
    borsh::from_slice(data)
}

#[cfg(blood)]
impl<const N: usize, const P: usize> BorshSerialize for crate::__blood_any::Any<N, P>
where
    Self: Serialize,
{
    fn serialize<W: Write>(&self, writer: &mut W) -> Result<()> {
        Serialize::serialize(self, &mut Writer(writer)).map_err(|fault| fault.0)
    }
}

#[cfg(blood)]
impl<const N: usize, const P: usize> BorshDeserialize for crate::__blood_any::Any<N, P>
where
    Self: DeserializeOwned,
{
    fn deserialize_reader<R: Read>(reader: &mut R) -> Result<Self> {
        serde::Deserialize::deserialize(&mut Reader(reader)).map_err(|fault| fault.0)
    }
}

/// serde wants an error type that it can make itself.
#[derive(Debug)]
struct Fault(Error);

impl Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Fault {}

impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        Fault(error)
    }
}

fn fault(message: impl Display) -> Fault {
    Fault(Error::new(ErrorKind::InvalidData, message.to_string()))
}

impl ser::Error for Fault {
    fn custom<T: Display>(message: T) -> Self {
        fault(message)
    }
}

impl de::Error for Fault {
    fn custom<T: Display>(message: T) -> Self {
        fault(message)
    }
}

type Done<T = ()> = std::result::Result<T, Fault>;

struct Writer<'a, W>(&'a mut W);

impl<W: Write> Writer<'_, W> {
    fn put(&mut self, value: &impl BorshSerialize) -> Done {
        Ok(value.serialize(self.0)?)
    }
    fn put_count(&mut self, count: Option<usize>) -> Done<&mut Self> {
        let count = count.ok_or_else(|| fault("a list without a length"))?;
        self.put(&u32::try_from(count).map_err(fault)?)?;
        Ok(self)
    }
    fn put_variant(&mut self, index: u32) -> Done<&mut Self> {
        self.put(&u8::try_from(index).map_err(fault)?)?;
        Ok(self)
    }
}

macro_rules! written {
    ($($name:ident: $type:ty),*) => { $(fn $name(self, value: $type) -> Done { self.put(&value) })* };
}

impl<W: Write> ser::Serializer for &mut Writer<'_, W> {
    type Ok = ();
    type Error = Fault;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = Self;
    type SerializeStructVariant = Self;

    written!(serialize_bool: bool, serialize_i8: i8, serialize_i16: i16, serialize_i32: i32, serialize_i64: i64);
    written!(serialize_u8: u8, serialize_u16: u16, serialize_u32: u32, serialize_u64: u64, serialize_str: &str);
    written!(serialize_f32: f32, serialize_f64: f64, serialize_bytes: &[u8], serialize_i128: i128, serialize_u128: u128);

    fn serialize_char(self, value: char) -> Done {
        self.put(&u32::from(value))
    }
    fn serialize_none(self) -> Done {
        self.put(&0u8)
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Done {
        self.put(&1u8)?;
        value.serialize(self)
    }
    fn serialize_unit(self) -> Done {
        Ok(())
    }
    fn serialize_unit_struct(self, _: &'static str) -> Done {
        Ok(())
    }
    fn serialize_unit_variant(self, _: &'static str, index: u32, _: &'static str) -> Done {
        self.put_variant(index).map(drop)
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(self, _: &'static str, value: &T) -> Done {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        index: u32,
        _: &'static str,
        value: &T,
    ) -> Done {
        value.serialize(self.put_variant(index)?)
    }
    fn serialize_seq(self, count: Option<usize>) -> Done<Self> {
        self.put_count(count)?;
        Ok(self)
    }
    fn serialize_tuple(self, _: usize) -> Done<Self> {
        Ok(self)
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Done<Self> {
        Ok(self)
    }
    fn serialize_tuple_variant(self, _: &'static str, index: u32, _: &'static str, _: usize) -> Done<Self> {
        self.put_variant(index)?;
        Ok(self)
    }
    fn serialize_map(self, count: Option<usize>) -> Done<Self> {
        self.put_count(count)?;
        Ok(self)
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Done<Self> {
        Ok(self)
    }
    fn serialize_struct_variant(self, _: &'static str, index: u32, _: &'static str, _: usize) -> Done<Self> {
        self.put_variant(index)?;
        Ok(self)
    }
    fn is_human_readable(&self) -> bool {
        false
    }
}

macro_rules! parts {
    ($($trait:ident: $function:ident($($key:ident)?)),*) => { $(
        impl<W: Write> ser::$trait for &mut Writer<'_, W> {
            type Ok = ();
            type Error = Fault;
            fn $function<T: Serialize + ?Sized>(&mut self, $($key: &'static str,)? value: &T) -> Done {
                $(let _ = $key;)?
                value.serialize(&mut **self)
            }
            fn end(self) -> Done {
                Ok(())
            }
        }
    )* };
}

parts!(SerializeSeq: serialize_element(), SerializeTuple: serialize_element(), SerializeTupleStruct: serialize_field());
parts!(SerializeTupleVariant: serialize_field(), SerializeStruct: serialize_field(name), SerializeStructVariant: serialize_field(name));

impl<W: Write> ser::SerializeMap for &mut Writer<'_, W> {
    type Ok = ();
    type Error = Fault;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Done {
        key.serialize(&mut **self)
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Done {
        value.serialize(&mut **self)
    }
    fn end(self) -> Done {
        Ok(())
    }
}

struct Reader<'a, R>(&'a mut R);

impl<R: Read> Reader<'_, R> {
    fn take<T: BorshDeserialize>(&mut self) -> Done<T> {
        Ok(T::deserialize_reader(self.0)?)
    }
    fn parts(&mut self, count: usize) -> Parts<'_, R> {
        Parts { reader: Reader(self.0), left: count }
    }
}

macro_rules! read {
    ($($name:ident: $visit:ident),*) => {
        $(fn $name<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> { visitor.$visit(self.take()?) })*
    };
}

impl<'de, R: Read> de::Deserializer<'de> for &mut Reader<'_, R> {
    type Error = Fault;

    read!(deserialize_bool: visit_bool, deserialize_i8: visit_i8, deserialize_i16: visit_i16, deserialize_i32: visit_i32);
    read!(deserialize_i64: visit_i64, deserialize_u8: visit_u8, deserialize_u16: visit_u16, deserialize_u32: visit_u32);
    read!(deserialize_u64: visit_u64, deserialize_f32: visit_f32, deserialize_f64: visit_f64, deserialize_str: visit_string);
    read!(deserialize_string: visit_string, deserialize_bytes: visit_byte_buf, deserialize_byte_buf: visit_byte_buf);
    read!(deserialize_i128: visit_i128, deserialize_u128: visit_u128);

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Done<V::Value> {
        Err(fault("the format does not say what comes next"))
    }
    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        self.deserialize_any(visitor)
    }
    fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        self.deserialize_any(visitor)
    }
    fn deserialize_char<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        let value = char::from_u32(self.take()?).ok_or_else(|| fault("no character"))?;
        visitor.visit_char(value)
    }
    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        if self.take()? { visitor.visit_some(self) } else { visitor.visit_none() }
    }
    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        visitor.visit_unit()
    }
    fn deserialize_unit_struct<V: Visitor<'de>>(self, _: &'static str, visitor: V) -> Done<V::Value> {
        visitor.visit_unit()
    }
    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, visitor: V) -> Done<V::Value> {
        visitor.visit_newtype_struct(self)
    }
    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        let count: u32 = self.take()?;
        visitor.visit_seq(self.parts(count as usize))
    }
    fn deserialize_tuple<V: Visitor<'de>>(self, count: usize, visitor: V) -> Done<V::Value> {
        visitor.visit_seq(self.parts(count))
    }
    fn deserialize_tuple_struct<V: Visitor<'de>>(self, _: &'static str, count: usize, visitor: V) -> Done<V::Value> {
        visitor.visit_seq(self.parts(count))
    }
    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        let count: u32 = self.take()?;
        visitor.visit_map(self.parts(count as usize))
    }
    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Done<V::Value> {
        visitor.visit_seq(self.parts(fields.len()))
    }
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Done<V::Value> {
        visitor.visit_enum(self)
    }
    fn is_human_readable(&self) -> bool {
        false
    }
}

/// The parts of a list, a map or a struct, of which so many are left.
struct Parts<'a, R> {
    reader: Reader<'a, R>,
    left: usize,
}

impl<'de, R: Read> de::SeqAccess<'de> for Parts<'_, R> {
    type Error = Fault;
    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Done<Option<T::Value>> {
        let Some(left) = self.left.checked_sub(1) else { return Ok(None) };
        self.left = left;
        seed.deserialize(&mut self.reader).map(Some)
    }
}

impl<'de, R: Read> de::MapAccess<'de> for Parts<'_, R> {
    type Error = Fault;
    fn next_key_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Done<Option<T::Value>> {
        de::SeqAccess::next_element_seed(self, seed)
    }
    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Done<T::Value> {
        seed.deserialize(&mut self.reader)
    }
}

impl<'de, R: Read> de::EnumAccess<'de> for &mut Reader<'_, R> {
    type Error = Fault;
    type Variant = Self;
    fn variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Done<(T::Value, Self)> {
        let index: u8 = self.take()?;
        let variant = seed.deserialize(IntoDeserializer::<Fault>::into_deserializer(u32::from(index)))?;
        Ok((variant, self))
    }
}

impl<'de, R: Read> de::VariantAccess<'de> for &mut Reader<'_, R> {
    type Error = Fault;
    fn unit_variant(self) -> Done {
        Ok(())
    }
    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Done<T::Value> {
        seed.deserialize(self)
    }
    fn tuple_variant<V: Visitor<'de>>(self, count: usize, visitor: V) -> Done<V::Value> {
        visitor.visit_seq(self.parts(count))
    }
    fn struct_variant<V: Visitor<'de>>(self, fields: &'static [&'static str], visitor: V) -> Done<V::Value> {
        visitor.visit_seq(self.parts(fields.len()))
    }
}
