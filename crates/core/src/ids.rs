//! Identifiers. Each is an opaque number, unique within one engine session; none is a file path, so ids can
//! be logged and returned to automation without exposing where the user keeps their images.

use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! id {
    ($(#[$doc:meta])* $name:ident, $prefix:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(u64);

        impl $name {
            /// The id with this number.
            pub const fn new(raw: u64) -> Self {
                $name(raw)
            }

            /// The number.
            pub const fn get(self) -> u64 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!($prefix, "-{}"), self.0)
            }
        }
    };
}

id!(
    /// An image open in the session (one entry of the queue).
    ImageId,
    "image"
);
id!(
    /// One enhancement job: a preview or a final render of one image.
    JobId,
    "job"
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_display_with_their_kind() {
        assert_eq!(ImageId::new(7).to_string(), "image-7");
        assert_eq!(JobId::new(3).to_string(), "job-3");
    }

    #[test]
    fn ids_serialize_as_plain_numbers() {
        assert_eq!(serde_json::to_string(&ImageId::new(42)).unwrap(), "42");
    }
}
