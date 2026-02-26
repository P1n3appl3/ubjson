use std::io::Empty;
use std::marker::PhantomData;
use std::num::{ParseIntError, TryFromIntError};

use nom::Finish;
use serde::de::{self, DeserializeSeed, SeqAccess, Visitor};
use serde::{forward_to_deserialize_any, Deserialize};

use crate::error::{UbjsonError as Error, UbjsonResult as Result};
use crate::{Container, Marker, Parsable};

pub struct Deserializer<'de> {
    bytes: &'de [u8],
    markers: Vec<Marker>, // for sequences with type hints
}

impl<'de> Deserializer<'de> {
    pub fn from_bytes(input: &'de [u8]) -> Self {
        Deserializer { bytes: input, markers: Vec::new() }
    }
}

pub fn from_bytes<'a, T>(b: &'a [u8]) -> Result<'a, T>
where
    T: Deserialize<'a>,
{
    let mut deserializer = Deserializer::from_bytes(b);
    let t = T::deserialize(&mut deserializer)?;
    if deserializer.bytes.is_empty() {
        Ok(t)
    } else {
        Err(Error::TrailingBytes)
    }
}

impl<'de> de::Deserializer<'de> for &mut Deserializer<'de> {
    type Error = Error<'de>;

    fn deserialize_any<V>(self, v: V) -> Result<'de, V::Value>
    where
        V: Visitor<'de>,
    {
        let (rest, container) = if let Some(m) = self.marker.last() {
         m.parse_to_container(self.bytes).finish()?
            
        }
            else {
        let (mut rest, mut marker) = Marker::parse(self.bytes).finish()?;
        while marker == Marker::Noop {
            (rest, marker) = Marker::parse(rest).finish()?;
        }
        if marker == Marker::ArrayStart {
            self.bytes = rest;
            return v.visit_seq(ArrayHelper::new(self));
        }
         marker.parse_to_container(rest).finish()?
                
            };
        self.bytes = rest;
        use crate::Container::*;
        match container {
            Null => v.visit_none(),
            Noop => unreachable!(),
            Boolean(b) => v.visit_bool(b),
            Int8(i) => v.visit_i8(i),
            Uint8(u) => v.visit_u8(u),
            Int16(i) => v.visit_i16(i),
            Int32(i) => v.visit_i32(i),
            Int64(i) => v.visit_i64(i),
            Float32(f) => v.visit_f32(f),
            Float64(f) => v.visit_f64(f),
            // TODO: parse these correctly: https://www.json.org/json-en.html#:~:text=number,-is
            HighPrecisionNumber(s) => v.visit_i128(s.parse().unwrap()), // TODO: handle error
            Char(c) => v.visit_char(c),
            String(s) => v.visit_str(&s),
            Array(_vec) => unreachable!("handled above"),
            Object(_map) => unreachable!("handled above"),
        }
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

struct ArrayHelper<'de> {
    de: &'de mut Deserializer<'de>,
    count: Option<usize>,
}

impl<'de> ArrayHelper<'de> {
    fn new(de: &mut Deserializer<'de>) -> Self {
        let mut out = Self { de: &mut *de, count: None, marker: None };
        if let &[b, rest @ ..] = out.de.bytes {
            if b == b'$' {
                out.marker = 
            }
        }
        out
    }
}

impl<'de> SeqAccess<'de> for ArrayHelper<'de> {
    type Error = Error<'de>;

    fn next_element_seed<T>(
        &mut self,
        seed: T,
    ) -> std::result::Result<Option<T::Value>, Self::Error>
    where
        T: DeserializeSeed<'de>,
    {
        if let Some(n) = self.count.as_mut() {
            if *n == 0 {
                return Ok(None);
            }
            *n -= 1;
        } else if *self.de.bytes.first().ok_or(Error::Empty)? == b']' {
            return Ok(None);
        }
        seed.deserialize(&mut *self.de).map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        self.count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bool() {
        let raw = b"T";
        let expected = true;
        assert_eq!(expected, from_bytes::<bool>(raw).unwrap());
    }

    #[test]
    fn array() {
        let raw = b"[FFT]";
        let expected = vec![false, false, true];
        assert_eq!(expected, from_bytes::<Vec<bool>>(raw).unwrap());
    }
}
