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
    /// Real-ESRGAN x4plus (RRDBNet): the photo model's faster version, softer than [`UpscaleModel::Photo`]'s; about
    /// twice as fast. Not offered on its own: "Photo" runs it when [`PhotoVersion::Faster`] is chosen.
    PhotoFast,
}

/// Which model "Photo" runs: a choice in Preferences, for the whole app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhotoVersion {
    /// The transformer (4xBHI DAT2 real): the most detail. Recommended.
    #[default]
    Detailed,
    /// Real-ESRGAN x4plus: about twice as fast, softer.
    Faster,
}

impl UpscaleModel {
    /// Every model a person picks from, in the order they are offered.
    pub const ALL: [UpscaleModel; 5] = [UpscaleModel::General, UpscaleModel::Photo, UpscaleModel::WebPhoto, UpscaleModel::Art, UpscaleModel::Text];

    /// The short English name the interface translates.
    pub fn label(self) -> &'static str {
        match self {
            UpscaleModel::General => "General",
            UpscaleModel::Photo => "Photo",
            UpscaleModel::WebPhoto => "Web photo",
            UpscaleModel::Art => "Art",
            UpscaleModel::Text => "Text",
            UpscaleModel::PhotoFast => "Photo (faster)",
        }
    }

    /// Every model RePixel can run: the ones offered and the versions behind them.
    pub const EVERY: [UpscaleModel; 6] =
        [UpscaleModel::General, UpscaleModel::Photo, UpscaleModel::WebPhoto, UpscaleModel::Art, UpscaleModel::Text, UpscaleModel::PhotoFast];

    /// The model that runs for this choice under `photo`: "Photo" is the faster version when that is chosen.
    pub fn resolve(self, photo: PhotoVersion) -> UpscaleModel {
        match (self, photo) {
            (UpscaleModel::Photo, PhotoVersion::Faster) => UpscaleModel::PhotoFast,
            (model, _) => model,
        }
    }

    /// The choice offered that this model answers for: "Photo" for its faster version.
    pub fn offered(self) -> UpscaleModel {
        match self {
            UpscaleModel::PhotoFast => UpscaleModel::Photo,
            model => model,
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
