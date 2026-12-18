//! Standard keys for Colora themes. Fixed point values bypass theme lookup.
use crate::Theme;

// Keep names, keys and fallbacks together. Values live in the existing theme chain.
macro_rules! metrics {
    ($family:ident, $prefix:literal, $( $variant:ident => $name:literal : $default:literal ),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $family { $($variant),+ }

        impl $family {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub fn named(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)+
                    _ => None,
                }
            }

            pub const fn key(self) -> &'static str {
                match self { $(Self::$variant => concat!($prefix, ".", $name)),+ }
            }

            pub const fn fallback(self) -> f32 {
                match self { $(Self::$variant => $default),+ }
            }

            pub fn resolve(self, theme: Option<&Theme>) -> f32 {
                theme.and_then(|t| t.find_metric(self.key()))
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .unwrap_or(self.fallback())
            }
        }
    };
}

metrics!(Spacing, "spacing",
    Xxs => "xxs": 2.0,
    Xs => "xs": 4.0,
    Small => "small": 8.0,
    Medium => "medium": 12.0,
    Large => "large": 16.0,
    Xl => "xl": 24.0,
    Xxl => "xxl": 32.0,
);
metrics!(Radius, "radius",
    Small => "small": 4.0,
    Medium => "medium": 8.0,
    Large => "large": 16.0,
);
// Seconds for timed animations.
metrics!(DurationToken, "duration",
    Quick => "quick": 0.15,
    Standard => "standard": 0.35,
    Slow => "slow": 0.6,
);
// Abstract Waves layer opacity.
metrics!(Thickness, "material",
    Thin => "thin": 0.55,
    Regular => "regular": 0.8,
    Thick => "thick": 1.0,
);
