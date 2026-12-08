# 2026-12-07 — Fine detail: Candle on Macs, Burn on Windows and Linux

The owner compared the Burn version of Fine detail's transformer with Candle on a Mac
([design/fine-detail-on-burn.md](../design/fine-detail-on-burn.md)) and decided that Macs keep Candle, a little
faster there with the same picture, while Windows and Linux use Burn.

## Changed

- `TransformerEngine::from_env` picks Candle on a Mac and Burn elsewhere. `REPIXEL_FINE_DETAIL_ENGINE=burn` or
  `candle` still overrides it, to compare the two. Nothing changes on a Mac.
- [design/windows-linux.md](../design/windows-linux.md):
  - decision 6 taken;
  - Fine detail on PCs is Burn from the same 8-bit file, with no smaller weights for now;
  - it is measured on real cards in step 6, and stays refused before the download until then.
- [design/fine-detail-on-burn.md](../design/fine-detail-on-burn.md) and
  [development.md](../development.md) say the same.

## Not done

- Fine detail is still refused off the Mac. Lifting that is part of the port, once it has run on real PCs.
