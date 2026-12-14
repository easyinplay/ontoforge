//! Checked byte cursor for the private `SIED` v1 parser.
//!
//! Every read validates the remaining length before slicing; arithmetic is
//! checked and errors carry no input.

/// Parser failure. The only public meaning is `InvalidEvidence`.
pub(crate) struct Bad;

pub(crate) type PResult<T> = Result<T, Bad>;

pub(crate) fn bad<T>() -> PResult<T> {
    Err(Bad)
}

/// Forward-only checked reader over the plaintext bytes.
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    pub(crate) fn is_done(&self) -> bool {
        self.at == self.data.len()
    }

    /// Current offset, for span capture.
    pub(crate) fn mark(&self) -> usize {
        self.at
    }

    /// Bytes consumed since `mark` (marks come only from `mark()`).
    pub(crate) fn span_from(&self, mark: usize) -> PResult<&'a [u8]> {
        self.data.get(mark..self.at).ok_or(Bad)
    }

    pub(crate) fn take(&mut self, n: usize) -> PResult<&'a [u8]> {
        let end = self.at.checked_add(n).ok_or(Bad)?;
        let s = self.data.get(self.at..end).ok_or(Bad)?;
        self.at = end;
        Ok(s)
    }

    pub(crate) fn expect(&mut self, bytes: &[u8]) -> PResult<()> {
        if self.take(bytes.len())? == bytes {
            Ok(())
        } else {
            bad()
        }
    }

    pub(crate) fn u8(&mut self) -> PResult<u8> {
        Ok(self.take(1)?[0])
    }

    pub(crate) fn u16(&mut self) -> PResult<u16> {
        Ok(u16::from_be_bytes(
            self.take(2)?.try_into().map_err(|_| Bad)?,
        ))
    }

    pub(crate) fn u32(&mut self) -> PResult<u32> {
        Ok(u32::from_be_bytes(
            self.take(4)?.try_into().map_err(|_| Bad)?,
        ))
    }

    pub(crate) fn i64(&mut self) -> PResult<i64> {
        Ok(i64::from_be_bytes(
            self.take(8)?.try_into().map_err(|_| Bad)?,
        ))
    }

    /// u32 length followed by that many bytes. The declared length is
    /// checked against `min..=max` before the slice is taken or scanned.
    pub(crate) fn bounded_text(&mut self, min: usize, max: usize) -> PResult<&'a str> {
        let n = usize::try_from(self.u32()?).map_err(|_| Bad)?;
        if n < min || n > max {
            return bad();
        }
        std::str::from_utf8(self.take(n)?).map_err(|_| Bad)
    }
}
