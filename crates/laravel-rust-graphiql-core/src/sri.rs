//! Subresource Integrity (SRI) hash parsing, generation, and constant-time verification.
//!
//! Provenance: security enhancement over `mll-lab/laravel-graphiql` v4.2.0 (MIT) implementing the
//! W3C Subresource Integrity specification (`sha256`, `sha384`, `sha512`).

use std::fmt;
use std::str::FromStr;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest as _, Sha256, Sha384, Sha512};
use subtle::ConstantTimeEq as _;

use crate::Error;

/// Supported cryptographic hash algorithms for W3C Subresource Integrity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SriAlgorithm {
    /// SHA-256 (`sha256-...`, 32-byte digest).
    Sha256,
    /// SHA-384 (`sha384-...`, 48-byte digest).
    Sha384,
    /// SHA-512 (`sha512-...`, 64-byte digest).
    Sha512,
}

impl SriAlgorithm {
    /// The lowercase algorithm prefix used in `integrity` attributes.
    #[must_use]
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Sha256 => "sha256",
            Self::Sha384 => "sha384",
            Self::Sha512 => "sha512",
        }
    }

    /// Expected raw digest length in bytes.
    #[must_use]
    pub const fn digest_len(self) -> usize {
        match self {
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Sha512 => 64,
        }
    }
}

/// A validated W3C Subresource Integrity hash (`sha256-...`, `sha384-...`, or `sha512-...`).
///
/// ```
/// use laravel_rust_graphiql_core::{SriAlgorithm, SriHash};
///
/// let hash = SriHash::compute(SriAlgorithm::Sha384, b"console.log('ok');");
/// assert!(hash.as_str().starts_with("sha384-"));
/// assert!(hash.verify("demo.js", b"console.log('ok');").is_ok());
/// ```
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SriHash {
    algorithm: SriAlgorithm,
    digest: Vec<u8>,
    formatted: String,
}

impl SriHash {
    /// Parses and validates an SRI hash expression of the form `<alg>-<base64>`.
    ///
    /// Rejects unknown algorithms, non-canonical or unpadded base64, whitespace, and wrong digest
    /// lengths.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidSriHash`] when `input` is not a valid SHA-256, SHA-384, or SHA-512
    /// SRI hash.
    pub fn parse(input: &str) -> Result<Self, Error> {
        let Some((alg_str, b64)) = input.split_once('-') else {
            return Err(Error::InvalidSriHash {
                value: input.to_owned(),
                reason: "expected `<algorithm>-<base64>` (for example `sha384-...`)".to_owned(),
            });
        };

        let algorithm = match alg_str {
            "sha256" => SriAlgorithm::Sha256,
            "sha384" => SriAlgorithm::Sha384,
            "sha512" => SriAlgorithm::Sha512,
            _ => {
                return Err(Error::InvalidSriHash {
                    value: input.to_owned(),
                    reason: format!(
                        "unsupported algorithm `{alg_str}`; expected `sha256`, `sha384`, or `sha512`"
                    ),
                });
            }
        };

        if b64.is_empty()
            || !b64
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
        {
            return Err(Error::InvalidSriHash {
                value: input.to_owned(),
                reason: "digest must be standard base64 with no whitespace".to_owned(),
            });
        }

        let digest = STANDARD.decode(b64).map_err(|err| Error::InvalidSriHash {
            value: input.to_owned(),
            reason: format!("invalid base64 digest: {err}"),
        })?;

        if digest.len() != algorithm.digest_len() {
            return Err(Error::InvalidSriHash {
                value: input.to_owned(),
                reason: format!(
                    "{} digest must decode to {} bytes, got {}",
                    algorithm.prefix(),
                    algorithm.digest_len(),
                    digest.len()
                ),
            });
        }

        // Canonicalize to ensure exact roundtrip representation.
        let canonical = format!("{}-{}", algorithm.prefix(), STANDARD.encode(&digest));
        if canonical != input {
            return Err(Error::InvalidSriHash {
                value: input.to_owned(),
                reason: "base64 digest is not canonically encoded".to_owned(),
            });
        }

        Ok(Self {
            algorithm,
            digest,
            formatted: canonical,
        })
    }

    /// Computes a new [`SriHash`] over `bytes` using `algorithm`.
    #[must_use]
    pub fn compute(algorithm: SriAlgorithm, bytes: &[u8]) -> Self {
        let digest = match algorithm {
            SriAlgorithm::Sha256 => Sha256::digest(bytes).to_vec(),
            SriAlgorithm::Sha384 => Sha384::digest(bytes).to_vec(),
            SriAlgorithm::Sha512 => Sha512::digest(bytes).to_vec(),
        };
        let formatted = format!("{}-{}", algorithm.prefix(), STANDARD.encode(&digest));
        Self {
            algorithm,
            digest,
            formatted,
        }
    }

    /// Verifies that `bytes` matches this SRI hash using constant-time digest comparison.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IntegrityMismatch`] when the computed digest does not match `self`.
    pub fn verify(&self, asset_name: &str, bytes: &[u8]) -> Result<(), Error> {
        let actual = Self::compute(self.algorithm, bytes);
        if bool::from(self.digest.as_slice().ct_eq(actual.digest.as_slice())) {
            Ok(())
        } else {
            Err(Error::IntegrityMismatch {
                asset: asset_name.to_owned(),
                expected: self.formatted.clone(),
                actual: actual.formatted,
            })
        }
    }

    /// The hash algorithm used by this digest.
    #[must_use]
    pub const fn algorithm(&self) -> SriAlgorithm {
        self.algorithm
    }

    /// The canonical `<algorithm>-<base64>` attribute value.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.formatted
    }
}

impl fmt::Display for SriHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.formatted)
    }
}

impl fmt::Debug for SriHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SriHash").field(&self.formatted).finish()
    }
}

impl FromStr for SriHash {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Serialize for SriHash {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.formatted)
    }
}

impl<'de> Deserialize<'de> for SriHash {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(serde::de::Error::custom)
    }
}

/// CORS setting emitted on `<script>` and `<link>` elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum CrossOrigin {
    /// `crossorigin="anonymous"` (required by browsers to enforce SRI on cross-origin assets).
    Anonymous,
    /// `crossorigin="use-credentials"`.
    UseCredentials,
}

impl CrossOrigin {
    /// The HTML attribute value.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Anonymous => "anonymous",
            Self::UseCredentials => "use-credentials",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_parse_and_verify_roundtrip_all_algorithms() {
        for alg in [SriAlgorithm::Sha256, SriAlgorithm::Sha384, SriAlgorithm::Sha512] {
            let hash = SriHash::compute(alg, b"graphiql-payload");
            let parsed = SriHash::parse(hash.as_str()).unwrap();
            assert_eq!(parsed, hash);
            assert_eq!(parsed.algorithm(), alg);
            assert!(parsed.verify("test.js", b"graphiql-payload").is_ok());
            assert!(matches!(
                parsed.verify("test.js", b"tampered"),
                Err(Error::IntegrityMismatch { .. })
            ));
        }
    }

    #[test]
    fn parse_rejects_malformed_hashes() {
        for bad in [
            "",
            "md5-AAAA",
            "sha1-AAAA",
            "sha256-",
            "sha384-not-valid-base64!!!",
            "sha384-AAAA",
            "sha384-DGyLxAyjq0f9SPpVevD6IgztCFlnMF6oW/XQGmfe+IsZ8TqEiDrcHkMLKI6fiB/Z ",
            "sha384-DGyLxAyjq0f9SPpVevD6IgztCFlnMF6oW/XQGmfe+IsZ8TqEiDrcHkMLKI6fiB/Z\n",
            "sha256-DGyLxAyjq0f9SPpVevD6IgztCFlnMF6oW/XQGmfe+IsZ8TqEiDrcHkMLKI6fiB/Z",
        ] {
            assert!(
                SriHash::parse(bad).is_err(),
                "expected invalid SRI hash to fail: {bad:?}"
            );
        }
    }
}
