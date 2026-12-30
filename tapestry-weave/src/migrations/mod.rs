use std::{fmt::Display, io::Write};

use serde::{Deserialize, Serialize, de::Error as DeError};
use serde_json::{Value, from_str, from_value, to_string, to_value};
use universal_weave::{
    rkyv::{
        access,
        api::high::to_bytes_in,
        from_bytes,
        rancor::{Error, Source},
        ser::{Writer, writer::IoWriter},
    },
    versioning::VersionedBytes,
};

use crate::weave::{
    ArchivedTapestryWeave, ArchivedTapestryWeaveInner, HEADER_MAGIC_BYTES, TapestryWeave,
    TapestryWeaveInner,
};

mod plaintext;

// v0.1.0 - v0.13.2
#[cfg(feature = "v0")]
mod v0;

#[derive(Serialize, Deserialize, Debug)]
struct VersionedJson {
    version: u64,
    data: Value,
}

impl TapestryWeave {
    /// Returns `true` if `bytes` starts with a valid Tapestry Loom document header.
    ///
    /// This function always returns `false` if `bytes.len() < 32`.
    pub fn is_header_valid(bytes: &[u8]) -> bool {
        bytes.starts_with(&HEADER_MAGIC_BYTES) && bytes.len() >= 32
    }
    /// Deserializes a [`TapestryWeave`] from the binary Tapestry Loom document format.
    ///
    /// `bytes` must be aligned to 16-byte boundaries, which can be accomplished using [`AlignedVec`](crate::util::AlignedVec).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() < 32 {
            return Err(Error::new(HeaderError::TooShort));
        }

        if let Some(versioned) = VersionedBytes::try_from_bytes(bytes, HEADER_MAGIC_BYTES) {
            match versioned.version {
                #[cfg(feature = "v0")]
                v0::FORMAT_VERSION => {
                    from_bytes::<v0::TapestryWeave, Error>(versioned.data).map(Self::from)
                }
                crate::weave::FORMAT_VERSION => {
                    from_bytes::<TapestryWeaveInner, Error>(versioned.data).map(Self::from)
                }
                _ => Err(Error::new(HeaderError::UnsupportedVersion)),
            }
        } else {
            Err(Error::new(HeaderError::BadHeader))
        }
    }
    /// Deserializes a [`TapestryWeave`] from the Tapestry Loom Migration Assistant JSON format.
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        let versioned = from_str::<VersionedJson>(json)?;

        match versioned.version {
            #[cfg(feature = "v0")]
            v0::FORMAT_VERSION => {
                from_value::<v0::TapestryWeave>(versioned.data).map(|weave| weave.into())
            }
            crate::weave::FORMAT_VERSION => {
                from_value::<TapestryWeaveInner>(versioned.data).map(|weave| weave.into())
            }
            _ => Err(serde_json::Error::custom("unsupported version")),
        }
    }
    /// Serializes a [`TapestryWeave`] into the binary Tapestry Loom document format.
    pub fn to_bytes_in<W: Write>(&self, writer: W) -> Result<(), Error> {
        let mut writer = IoWriter::new(writer);

        // Copied from VersionedBytes::write_header()
        writer.write(&HEADER_MAGIC_BYTES)?;
        writer.write(&crate::weave::FORMAT_VERSION.to_le_bytes())?;

        debug_assert!(self.as_ref().validate());
        to_bytes_in::<IoWriter<W>, Error>(self.as_ref(), writer)?;

        Ok(())
    }
    /// Serializes a [`TapestryWeave`] into the Tapestry Loom Migration Assistant JSON format.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        debug_assert!(self.as_ref().validate());

        to_string(&VersionedJson {
            version: crate::weave::FORMAT_VERSION,
            data: to_value(self.as_ref())?,
        })
    }
}

impl<'a> ArchivedTapestryWeave<'a> {
    /// Loads a [`ArchivedTapestryWeave`] from the binary Tapestry Loom document format using zero-copy deserialization.
    ///
    /// `bytes` must be aligned to 16-byte boundaries, which can be accomplished using [`AlignedVec`](crate::util::AlignedVec).
    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.len() < 32 {
            return Err(Error::new(HeaderError::TooShort));
        }

        if let Some(versioned) = VersionedBytes::try_from_bytes(bytes, HEADER_MAGIC_BYTES) {
            if versioned.version == crate::weave::FORMAT_VERSION {
                access::<ArchivedTapestryWeaveInner, Error>(versioned.data).map(Self::from)
            } else {
                Err(Error::new(HeaderError::UnsupportedVersion))
            }
        } else {
            Err(Error::new(HeaderError::BadHeader))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
enum HeaderError {
    UnsupportedVersion,
    BadHeader,
    TooShort,
}

impl Display for HeaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HeaderError::UnsupportedVersion => {
                write!(f, "unsupported version")
            }
            HeaderError::BadHeader => {
                write!(f, "header contains incorrect magic bytes")
            }
            HeaderError::TooShort => {
                write!(f, "input is too short")
            }
        }
    }
}

impl std::error::Error for HeaderError {}
