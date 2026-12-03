# 2026-12-03 — Crop panel and crop shapes

The crop button now opens a crop panel in place of the settings, while the frame is over the picture. Shapes are
chosen from cards, each showing the picture itself cut to that shape with a plain name and its ratio under it, so no
one has to know what 16:9 means: Free, Original, Square, Portrait, Phone, Photo, Classic, Wide and Custom (a width and
height of one's own). A tooltip on each says what the shape is for. Picking one makes the largest frame of it around
the frame's centre; a turn button stands the shape upright or lays it down. Dragging an edge or corner, or drawing a
new frame, keeps the shape (with Free, Shift keeps the frame's own proportions). The panel also shows the crop's size,
what it enlarges to, and its place and size in pixels, then Cancel and Apply: Cancel and Escape put back the crop the
image had when the panel opened; Apply and Enter keep it.

The frame on the picture is redrawn: corner brackets and edge grips in place of square handles (the one under the
pointer in the accent colour), a hairline outline, thirds guides the whole time, deeper shading outside the crop, and
the size centred at its top while dragging. Turning the frame by an angle is not offered.

For automation, core has `CropRatio` and `Region::with_ratio`, the engine registers `image.fit_crop`, and
`repixel-cli upscale --crop-ratio W:H` enlarges the largest centred part of that ratio; it cannot be combined with
`--crop`.

Rotate: the crop panel's Rotate section turns the picture a quarter left or right, mirrors it (left and right) or flips
it (top and bottom). Each image keeps its own orientation (core `Orientation`: a mirror, then quarter turns). The crop
moves with the picture so the same pixels stay inside it, and a shape the frame keeps swaps on a quarter turn. The
view, the navigator and the queue thumbnails show the picture turned, and a result made at another turn is compared
with the original turned as it was made. The job turns the picture before it crops. Cancel puts the orientation back
too. Automation: `image.orient`, `repixel-cli upscale --rotate 90|180|270` and `--flip horizontal|vertical`.

Straighten: under the turns, a slider centred on level turns the picture by a fine angle either way, −45° to 45° in
tenths of a degree (core `Straighten`, kept to a hundredth), with a button each side that tilts it a tenth, an angle
field for an exact value and a Level button. While the slider is dragged the picture is drawn turned on the graphics
card over a fine level grid, and the angle is set when the drag ends. The picture turns about its centre and is
enlarged just enough to fill its frame, so it keeps its size and its crop. The job straightens after the quarter turns
and before the crop; thumbnails and comparisons follow it, a mirror turns it the other way, and Cancel puts it back.
Automation: `image.straighten` and `repixel-cli upscale --straighten DEGREES`.

Also fixed: the queue's Output size and Scale columns now follow the crop and the turn, as the panel's Output does.

After Apply, the view shows the picture as it is enhanced (turned, levelled and cut to the crop), fitted, and the
navigator and the status bar's size follow it; the crop tool shows the whole picture again, fitted. The crop panel
opens with Shape open and Rotate and Crop size closed, each time. A shape card is lit by an exact match first, so
16:9 lights Wide rather than Phone laid down.
