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
    /// 4xBHI DAT2 real (DAT, a transformer): photos with fine natural texture (fur, foliage, landscapes), also with
    /// noise, blur and compression. The most detail and the slowest; needs a graphics card.
    Photo,
    /// 4xNomosWebPhoto RealPLKSR: trained on downscaled, recompressed web photos (blur, noise, JPEG and WebP
    /// artefacts). Slower; needs a graphics card.
    WebPhoto,
    /// Real-ESRGAN Anime v3: the General model's compact network trained for drawings, anime and cartoons.
    Art,
    /// 2x Text2HD (RealPLKSR, 2×): screenshots, scans and graphics with text. Needs a graphics card.
    Text,
}

impl UpscaleModel {
    /// Every model, in the order they are offered.
    pub const ALL: [UpscaleModel; 5] = [UpscaleModel::General, UpscaleModel::Photo, UpscaleModel::WebPhoto, UpscaleModel::Art, UpscaleModel::Text];

    /// The short English name the interface translates.
    pub fn label(self) -> &'static str {
        match self {
            UpscaleModel::General => "General",
            UpscaleModel::Photo => "Photo",
            UpscaleModel::WebPhoto => "Web photo",
            UpscaleModel::Art => "Art",
            UpscaleModel::Text => "Text",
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
