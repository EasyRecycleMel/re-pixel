//! Which upscale model an enhancement uses. Each is its own tool in the shared AI layer, installed and bound on its
//! own, so a person can have one, the other or both.

use serde::{Deserialize, Serialize};

/// An upscale model RePixel offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpscaleModel {
    /// Real-ESRGAN General v3: small and fast, for photos that are a little soft.
    #[default]
    General,
    /// 4xNomosWebPhoto RealPLKSR: trained on downscaled, recompressed web photos (blur, noise, JPEG and WebP
    /// artefacts). Slower; needs a graphics card.
    WebPhoto,
}

impl UpscaleModel {
    /// Every model, in the order they are offered.
    pub const ALL: [UpscaleModel; 2] = [UpscaleModel::General, UpscaleModel::WebPhoto];

    /// The short English name the interface translates.
    pub fn label(self) -> &'static str {
        match self {
            UpscaleModel::General => "General",
            UpscaleModel::WebPhoto => "Web photo",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_json_form_is_snake_case() {
        assert_eq!(serde_json::to_string(&UpscaleModel::WebPhoto).unwrap(), r#""web_photo""#);
        assert_eq!(serde_json::from_str::<UpscaleModel>(r#""general""#).unwrap(), UpscaleModel::General);
    }
}
