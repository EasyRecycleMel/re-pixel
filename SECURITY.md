# Security

Please report vulnerabilities privately through GitHub's security advisories for this repository
("Security" → "Report a vulnerability"), not in public issues.

## Design commitments

- Images are processed locally. RePixel sends no image anywhere and enables no hosted AI provider on its own.
- No telemetry, no account. Network access is limited to explicit actions (model downloads, update checks when
  enabled).
- Model files are verified by SHA-256 before use; Python pickle formats (`.pth`, `.ckpt`, `.pt`, `.pkl`) are never
  loaded at run time.
- Decoding is bounded: image dimensions are checked against fixed limits before allocation, and malformed input
  produces an error, never a crash.
- Exports never overwrite the source; automation access is limited to explicit read and write roots.
- Reports and logs name files, not their full paths.
