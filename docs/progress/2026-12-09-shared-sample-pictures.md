# Shared sample pictures

Trying the app by hand used whatever picture was at hand, which differed between the Mac and the Windows PC, and the
picture used most recently (a blurred copy of an Unsplash photo) cannot be committed: the Unsplash License is not on
craft-contrib's licence list and the standard excludes stock photos (clean-room standard, sections 3.4 and 4).

## Changed

- `samples/sample-compressed.jpg` (1067 × 1600 px, strongly blurred, JPEG quality 0.05, about 44 KB) is the picture to
  enlarge or restore; `samples/sample-original.jpg` is the same cut, sharp, to compare a result with. Both come from
  "Bonanni portrait" by Jorge Jaramillo, uploaded to Wikimedia Commons by the photographer as his own work under
  CC BY-SA 4.0, and keep that licence. How they were made: `samples/README.md`. Credited in `ATTRIBUTION.md` and
  `NOTICE`; camera metadata removed.
- `.gitignore`: only the README and the two shared pictures in `samples/` are tracked; any other picture put there
  stays local, as before.

## Departure from a SHOULD

The clean-room standard (section 6.2) says test pictures should not show people. This one does, because face
restoration can only be tried on a face. It is a posed shoot published by the photographer himself.

## Checked

- The downloaded file matches the SHA-1 Commons gives for it (`f6bd8fc9…1ae0d271`).
- `repixel-cli inspect` opens both as 1067 × 1600, 8-bit RGB JPEGs; neither holds camera or editing metadata.
- `git status` shows the two pictures and the README in `samples/`, and still ignores the local `samples/sample.jpg`.

## Not done

- No upscale run on the new pictures yet.
