//! Embedded ICC profiles to sRGB, for display buffers, through craft-cms.

use craft::cms::{Builtin, Intent, Profile, Transform};

/// What happened to a source's colours on the way to an sRGB display buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorHandling {
    /// No embedded profile: the pixels are taken as sRGB, as the web and most viewers do.
    AssumedSrgb,
    /// The embedded profile already describes sRGB.
    AlreadySrgb,
    /// Converted from the embedded RGB (or grey) profile to sRGB, relative colorimetric with black point
    /// compensation.
    Converted,
    /// The embedded profile was not applied; the reason says why (a CMYK profile, a damaged profile).
    NotApplied(String),
}

/// Converts `rgba` (straight alpha, 8 bits per channel) from `icc` to sRGB in place. Alpha is kept.
pub(crate) fn to_srgb(icc: Option<&[u8]>, rgba: &mut [u8]) -> ColorHandling {
    let Some(icc) = icc else { return ColorHandling::AssumedSrgb };
    let profile = match Profile::parse(icc) {
        Ok(p) => p,
        Err(e) => return ColorHandling::NotApplied(format!("the embedded colour profile could not be read ({e})")),
    };
    // The decoder expands grey to RGB, so a grey profile is applied as its RGB equivalent.
    let profile = match profile.channels() {
        3 => profile,
        1 => match profile.gray_as_rgb() {
            Some(p) => p,
            None => return ColorHandling::NotApplied("the embedded grey profile has no RGB equivalent".to_owned()),
        },
        n => return ColorHandling::NotApplied(format!("the embedded profile has {n} channels; only RGB and grey profiles are applied")),
    };
    let srgb = Builtin::Srgb.profile();
    if profile.same_colors(srgb) {
        return ColorHandling::AlreadySrgb;
    }
    let transform = match Transform::new(&profile, srgb, Intent::RelativeColorimetric, true) {
        Ok(t) => t,
        Err(e) => return ColorHandling::NotApplied(format!("no transform from the embedded profile to sRGB ({e})")),
    };
    let source = rgba.to_vec();
    match transform.convert_u8(&source, 4, rgba, 4, true) {
        Ok(()) => ColorHandling::Converted,
        Err(e) => {
            rgba.copy_from_slice(&source);
            ColorHandling::NotApplied(format!("the colour conversion failed ({e})"))
        }
    }
}

/// The sRGB profile's bytes, embedded in exports of sRGB pixels.
pub(crate) fn srgb_icc() -> Vec<u8> {
    Builtin::Srgb.profile().to_bytes().as_ref().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_profile_is_assumed_srgb_and_untouched() {
        let mut px = vec![10, 20, 30, 40];
        assert_eq!(to_srgb(None, &mut px), ColorHandling::AssumedSrgb);
        assert_eq!(px, vec![10, 20, 30, 40]);
    }

    #[test]
    fn an_srgb_profile_changes_nothing() {
        let mut px = vec![10, 20, 30, 40];
        assert_eq!(to_srgb(Some(&srgb_icc()), &mut px), ColorHandling::AlreadySrgb);
        assert_eq!(px, vec![10, 20, 30, 40]);
    }

    #[test]
    fn a_wide_gamut_profile_moves_saturated_colours_and_keeps_alpha() {
        let p3 = Builtin::DisplayP3.profile().to_bytes();
        // An orange inside both gamuts: P3's red primary is more saturated than sRGB's, so the same colour
        // needs more red and less green in sRGB numbers. Alpha is copied through.
        let mut px = vec![200, 100, 50, 77];
        assert_eq!(to_srgb(Some(&p3), &mut px), ColorHandling::Converted);
        assert!(px[0] > 200 && px[1] < 100, "{px:?}");
        assert_eq!(px[3], 77);
    }

    #[test]
    fn garbage_profiles_are_reported_not_applied() {
        let mut px = vec![1, 2, 3, 4];
        assert!(matches!(to_srgb(Some(b"not a profile"), &mut px), ColorHandling::NotApplied(_)));
        assert_eq!(px, vec![1, 2, 3, 4]);
    }
}
