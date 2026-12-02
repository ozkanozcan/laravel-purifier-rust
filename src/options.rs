use std::fmt;
use std::str::FromStr;

use crate::error::Error;

macro_rules! option_enum {
    ($(#[$meta:meta])* $name:ident, $kind:literal, { $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$vmeta])* $variant),+
        }

        impl $name {
            /// The lowercase name used in configuration.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl FromStr for $name {
            type Err = Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                match value.trim().to_ascii_lowercase().as_str() {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(Error::InvalidOption { kind: $kind, value: value.to_owned() }),
                }
            }
        }
    };
}

option_enum! {
    /// What happens to markup that the profile does not allow.
    Mode, "mode", {
        /// Remove the tag and keep its text content. Scripts, styles and other dangerous
        /// containers are removed together with their content.
        Strip => "strip",
        /// Show the tag as visible text: `<blink>` becomes `&lt;blink&gt;`.
        Escape => "escape",
    }
}

option_enum! {
    /// What happens to the `target` attribute of links.
    Target, "target", {
        /// Remove `target` from every link (the default).
        Strip => "strip",
        /// Keep `target="_blank"` and `target="_self"` that the author wrote; other values are removed.
        Keep => "keep",
        /// Force `target="_blank"` on every link.
        Blank => "blank",
    }
}

option_enum! {
    /// What happens to relative URLs such as `/docs` or `../image.png`.
    RelativeUrls, "relative URL policy", {
        /// Keep relative URLs.
        Allow => "allow",
        /// Remove the attribute that holds a relative URL.
        Deny => "deny",
    }
}
