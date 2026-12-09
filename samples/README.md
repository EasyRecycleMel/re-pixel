# Sample pictures

Two pictures for trying RePixel by hand (the window, `repixel-cli`, speed and memory checks) on every computer, so
results can be compared between runs and machines. Tests do not read them.

| File | What it is |
|---|---|
| `sample-compressed.jpg` | The picture to enlarge or restore: 1067 × 1600 px, strongly blurred and saved at very low JPEG quality (about 44 KB). |
| `sample-original.jpg` | The same cut of the photo at the same size, sharp and saved at high JPEG quality, to compare a result with. |

## Where they come from

Both are made from "Bonanni portrait" by Jorge Jaramillo, a photo of the model Mariangela Bonanni Randazzo, which he
uploaded to Wikimedia Commons as his own work under Creative Commons Attribution-ShareAlike 4.0 International
(https://commons.wikimedia.org/wiki/File:Bonanni_portrait.jpg, the 5061 × 5061 px file uploaded on 2019-08-12, SHA-1
`f6bd8fc9e8aff94219ebeeadaebd81f91ae0d271`). The two files here are changed from it and are under the same licence,
CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/); the rest of the repository keeps its own licence.

How they were made, on 2026-12-09:

1. The middle 3374 × 5061 px of the photo was cut out (a 2 : 3 portrait) and shrunk to 1067 × 1600 px (macOS `sips`).
2. `sample-original.jpg`: that picture saved as JPEG at quality 0.9 with Core Image, without the camera's metadata.
3. `sample-compressed.jpg`: that picture given a Gaussian blur (Core Image, σ 5 px) and saved as JPEG at quality 0.05
   with Core Image, without the camera's metadata.

The photo shows a person, which craft-contrib's clean-room standard (section 6.2) asks test pictures to avoid; it is
used anyway because face restoration can only be tried on a face. It is a posed shoot published by the photographer
himself, and the pictures are used only to try the app, not to advertise it.

Any other picture you put in this folder stays on your computer: git ignores it.
