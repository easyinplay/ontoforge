//! Borrowed typed views of encoded attribute values (private).

use super::cursor::{Bad, PResult, Reader, bad};
use crate::session_identity::{MAX_LIST_ELEMENTS, MAX_STRING_BYTES};

/// A borrowed view of one encoded attribute value. List variants keep the
/// encoded item span so validation and materialization can walk the same
/// bytes without an intermediate owned collection.
pub(crate) enum ValueView<'a> {
    Null,
    Str(&'a str),
    Int(i64),
    Bool(bool),
    /// Non-empty string list: encoded `text` items, in order.
    StrList {
        count: u32,
        items: &'a [u8],
    },
    /// Non-empty int list: `count * 8` big-endian bytes, in order.
    IntList {
        count: u32,
        items: &'a [u8],
    },
    EmptyList,
}

/// Reads tag + payload for one attribute value. Rejects unknown tags,
/// non-canonical bool bytes and out-of-range declared lengths/counts before
/// the bytes are taken or walked.
pub(crate) fn read_value<'a>(r: &mut Reader<'a>) -> PResult<ValueView<'a>> {
    match r.u8()? {
        0x00 => Ok(ValueView::Null),
        0x01 => Ok(ValueView::Str(r.bounded_text(0, MAX_STRING_BYTES)?)),
        0x02 => Ok(ValueView::Int(r.i64()?)),
        0x03 => match r.u8()? {
            0x00 => Ok(ValueView::Bool(false)),
            0x01 => Ok(ValueView::Bool(true)),
            _ => bad(),
        },
        0x04 => {
            let count = r.u32()?;
            // The declared count is bounded before any walk or allocation.
            if count == 0 || usize::try_from(count).map_err(|_| Bad)? > MAX_LIST_ELEMENTS {
                return bad();
            }
            let mark = r.mark();
            let mut n = count;
            while n > 0 {
                r.bounded_text(0, MAX_STRING_BYTES)?;
                n -= 1;
            }
            Ok(ValueView::StrList {
                count,
                items: r.span_from(mark)?,
            })
        }
        0x05 => {
            let count = r.u32()?;
            if count == 0 || usize::try_from(count).map_err(|_| Bad)? > MAX_LIST_ELEMENTS {
                return bad();
            }
            let n = usize::try_from(count)
                .ok()
                .and_then(|c| c.checked_mul(8))
                .ok_or(Bad)?;
            let span = r.take(n)?;
            Ok(ValueView::IntList { count, items: span })
        }
        0x06 => Ok(ValueView::EmptyList),
        _ => bad(),
    }
}
