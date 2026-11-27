use crate::error::ProtocolError;
use crate::string::{decode_string_with_max, encode_string};
use crate::traits::{Decode, Encode};
use bytes::BufMut;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Identifier {
    namespace: String,
    path: String,
}

fn valid_namespace(s: &str) -> bool {
    s.bytes()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.'))
}

fn valid_path(s: &str) -> bool {
    s.bytes()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.' | b'/'))
}

impl Identifier {
    pub const DEFAULT_NAMESPACE: &'static str = "minecraft";

    pub fn new(namespace: &str, path: &str) -> Result<Self, ProtocolError> {
        if !valid_namespace(namespace) || !valid_path(path) {
            return Err(ProtocolError::InvalidIdentifier(format!(
                "{namespace}:{path}"
            )));
        }
        Ok(Self {
            namespace: namespace.to_owned(),
            path: path.to_owned(),
        })
    }

    pub fn parse(s: &str) -> Result<Self, ProtocolError> {
        match s.split_once(':') {
            Some((ns, path)) => {
                let ns = if ns.is_empty() {
                    Self::DEFAULT_NAMESPACE
                } else {
                    ns
                };
                Self::new(ns, path)
            }
            None => Self::new(Self::DEFAULT_NAMESPACE, s),
        }
    }

    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

impl fmt::Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.namespace, self.path)
    }
}

impl Encode for Identifier {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        encode_string(&self.to_string(), buf);
    }
}

impl Decode for Identifier {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        Identifier::parse(&decode_string_with_max(buf, 32767)?)
    }
}
