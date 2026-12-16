#![forbid(unsafe_code)]

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RequestError {
    Version,
    Choices,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionId(String);

impl DecisionId {
    /// Parses a decision ID using the final `.v` as the separator between the
    /// namespace and version. The namespace must not be empty after trimming.
    ///
    /// The version must be a positive ASCII decimal: it consists of one or more
    /// ASCII digits, with at least one nonzero digit. It is checked without
    /// converting it to an integer.
    ///
    /// The input is preserved verbatim, including namespace whitespace and any
    /// leading zeroes in the version.
    pub fn parse(s: &str) -> Result<Self, RequestError> {
        let (name, v) = s.rsplit_once(".v").ok_or(RequestError::Version)?;
        if name.trim().is_empty()
            || v.is_empty()
            || !v.bytes().all(|b| b.is_ascii_digit())
            || v.bytes().all(|b| b == b'0')
        {
            return Err(RequestError::Version);
        }
        Ok(Self(s.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
