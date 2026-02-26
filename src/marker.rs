use crate::{
    parse_length, parse_one, values::string::StringValue, Container, Parsable, UbjsonError,
};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, num_enum::TryFromPrimitive, num_enum::IntoPrimitive,
)]
#[repr(u8)]
pub enum Marker {
    Null = b'Z',
    Noop = b'N',
    True = b'T',
    False = b'F',
    Int8 = b'i',
    Uint8 = b'U',
    Int16 = b'I',
    Int32 = b'l',
    Int64 = b'L',
    Float32 = b'd',
    Float64 = b'D',
    HighPrecisionNumber = b'H',
    Char = b'C',
    String = b'S',
    ArrayStart = b'[',
    ArrayEnd = b']',
    ObjectStart = b'{',
    ObjectEnd = b'}',
}

impl<'a> Parsable<'a> for Marker {
    fn parse(i: &'a [u8]) -> nom::IResult<&'a [u8], Self, UbjsonError<'a>> {
        use std::convert::TryFrom as _;
        let (i, marker) =
            nom::combinator::map_res(nom::number::streaming::be_u8, Marker::try_from)(i)?;
        Ok((i, marker))
    }
}

impl Marker {
    pub fn parse_to_container(
        self,
        i: &[u8],
    ) -> nom::IResult<&[u8], Container<'_>, UbjsonError<'_>> {
        match self {
            Marker::Null => Ok((i, Container::Null)),
            Marker::Noop => Ok((i, Container::Noop)),
            Marker::True => Ok((i, Container::Boolean(true))),
            Marker::False => Ok((i, Container::Boolean(false))),
            Marker::Int8 => {
                nom::combinator::map(nom::number::streaming::be_i8, Container::Int8)(i)
            }
            Marker::Uint8 => {
                nom::combinator::map(nom::number::streaming::be_u8, Container::Uint8)(i)
            }
            Marker::Int16 => {
                nom::combinator::map(nom::number::streaming::be_i16, Container::Int16)(i)
            }
            Marker::Int32 => {
                nom::combinator::map(nom::number::streaming::be_i32, Container::Int32)(i)
            }
            Marker::Int64 => {
                nom::combinator::map(nom::number::streaming::be_i64, Container::Int64)(i)
            }
            Marker::Float32 => {
                nom::combinator::map(nom::number::streaming::be_f32, Container::Float32)(i)
            }
            Marker::Float64 => {
                nom::combinator::map(nom::number::streaming::be_f64, Container::Float64)(i)
            }
            Marker::Char => nom::combinator::map(nom::number::streaming::be_u8, |n| {
                Container::Char(n as char)
            })(i),
            Marker::HighPrecisionNumber => {
                let (i, result) = StringValue::parse(i)?;
                Ok((i, Container::HighPrecisionNumber(result.unwrap())))
            }
            Marker::String => {
                let (i, result) = StringValue::parse(i)?;
                Ok((i, Container::String(result.unwrap())))
            }
            Marker::ArrayStart => {
                let (i, mut specialized_parser, mut maybe_count) = {
                    let (i, maybe_type_marker): (&[u8], Option<&[u8]>) =
                        nom::combinator::opt(nom::bytes::streaming::tag("$"))(i)?;
                    let (i, mut maybe_type): (&[u8], Option<Marker>) =
                        nom::combinator::cond(maybe_type_marker.is_some(), Marker::parse)(
                            i,
                        )?;
                    let (i, maybe_count_marker): (&[u8], Option<&[u8]>) =
                        nom::combinator::opt(nom::bytes::streaming::tag("#"))(i)?;
                    let (i, maybe_count): (&[u8], Option<usize>) = nom::combinator::cond(
                        maybe_count_marker.is_some(),
                        parse_length,
                    )(i)?;

                    let specialized_parser = maybe_type.take().map(|mtype| {
                        move |i| -> nom::IResult<&[u8], Container, UbjsonError> {
                            let (i, marker) = Marker::parse(i)?;
                            if marker != mtype {
                                return Err(nom::Err::Error(
                                    UbjsonError::UnexpectedMarker {
                                        expected: mtype,
                                        actual: marker,
                                    },
                                ));
                            }
                            marker.parse_to_container(i)
                        }
                    });

                    (i, specialized_parser, maybe_count)
                };

                let (i, values) = if let Some(count) = maybe_count.take() {
                    if let Some(specialized_parser) = specialized_parser.take() {
                        nom::multi::many_m_n(count, count, specialized_parser)(i)
                    } else {
                        nom::multi::many_m_n(count, count, parse_one)(i)
                    }
                } else {
                    let (i, (values, _)) = nom::multi::many_till(
                        parse_one,
                        nom::bytes::streaming::tag(&[Marker::ArrayEnd as u8]),
                    )(i)?;
                    Ok((i, values))
                }?;

                Ok((i, Container::Array(values)))
            }
            Marker::ObjectStart => {
                let (i, mut specialized_value_parser, mut maybe_count) = {
                    let (i, maybe_type_marker): (&[u8], Option<&[u8]>) =
                        nom::combinator::opt(nom::bytes::streaming::tag("$"))(i)?;
                    let (i, mut maybe_type): (&[u8], Option<Marker>) =
                        nom::combinator::cond(maybe_type_marker.is_some(), Marker::parse)(
                            i,
                        )?;
                    let (i, maybe_count_marker): (&[u8], Option<&[u8]>) =
                        nom::combinator::opt(nom::bytes::streaming::tag("#"))(i)?;
                    let (i, maybe_count): (&[u8], Option<usize>) = nom::combinator::cond(
                        maybe_count_marker.is_some(),
                        parse_length,
                    )(i)?;

                    let specialized_parser = maybe_type.take().map(|mtype| {
                        move |i| -> nom::IResult<&[u8], Container, UbjsonError> {
                            let (i, marker) = Marker::parse(i)?;
                            if marker != mtype {
                                return Err(nom::Err::Error(
                                    UbjsonError::UnexpectedMarker {
                                        expected: mtype,
                                        actual: marker,
                                    },
                                ));
                            }
                            marker.parse_to_container(i)
                        }
                    });

                    (i, specialized_parser, maybe_count)
                };

                let (i, values) = if let Some(count) = maybe_count.take() {
                    if let Some(specialized_value_parser) = specialized_value_parser.take()
                    {
                        nom::multi::many_m_n(
                            count,
                            count,
                            nom::sequence::pair(
                                StringValue::parse,
                                specialized_value_parser,
                            ),
                        )(i)
                    } else {
                        nom::multi::many_m_n(
                            count,
                            count,
                            nom::sequence::pair(StringValue::parse, parse_one),
                        )(i)
                    }
                } else {
                    let (i, (values, _)) = nom::multi::many_till(
                        nom::sequence::pair(StringValue::parse, parse_one),
                        nom::bytes::streaming::tag(&[Marker::ObjectEnd as u8]),
                    )(i)?;
                    Ok((i, values))
                }?;

                let hash: std::collections::HashMap<std::borrow::Cow<str>, Container, _> =
                    values
                        .into_iter()
                        .map(|(sval, container)| (sval.unwrap(), container))
                        .collect();
                Ok((i, Container::Object(hash)))
            }
            marker => Err(nom::Err::Error(UbjsonError::ExtraMarker(marker))),
        }
    }
}
