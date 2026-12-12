# Engine assets

Bundled into `kemxtri-engine` with `include_bytes!`, so print output never depends on what is installed on the PC.

| File | Source | sha256 |
| ---- | ------ | ------ |
| `GeistMono-Bold.ttf` | [Geist v1.9.2](https://github.com/vercel/geist-font/releases/tag/v1.9.2), `geist-font/GeistMono/ttf/` | `8e4dd6ba6c0d420537f400c64cdc130969ab7a4425bb799aa3e07b961dd3062f` |
| `Geist-Bold.ttf` | Geist v1.9.2, `geist-font/Geist/ttf/` | `1c24df313b8ddc9550e060cfe5321c6374997f2892880af303b5ded45fed2582` |
| `Geist-Regular.ttf` | [vercel/geist-font](https://github.com/vercel/geist-font) `main`, `fonts/Geist/ttf/` | `85a1c6b18a6b0a06dfe9fd4f6d6a5d4979f74ec861eaef4bc7868b5492b8a117` |
| `Geist-Italic.ttf` | vercel/geist-font `main`, `fonts/Geist/ttf/` | `be622eb7f66b89bd64575fca1436192019c923e2cd3cc9abe7506a9c50c9f5ba` |
| `Geist-BoldItalic.ttf` | vercel/geist-font `main`, `fonts/Geist/ttf/` | `d6d98ff8e71179bd3fcb20162afeb544918ee366b29d973124dd2d898718d5dc` |
| `GeistMono-Regular.ttf` | vercel/geist-font `main`, `fonts/GeistMono/ttf/` | `5a0de4b3d54ab272f76a1d8c84b7fb24c67bbec6591d5300e61c7bc10094b6c8` |
| `GeistMono-Italic.ttf` | vercel/geist-font `main`, `fonts/GeistMono/ttf/` | `c249093c0f30720afc801c9e8ca1e8c718809cf56860875a590ad69bc803dfbb` |
| `GeistMono-BoldItalic.ttf` | vercel/geist-font `main`, `fonts/GeistMono/ttf/` | `b7c96991c157b37a59d0d44304dadd1beb75f1b053acaf6fd42567e1415ed2e3` |
| `OFL.txt` | Geist v1.9.2, `geist-font/OFL.txt` (license of both fonts) | — |
| `Geist-OFL.txt` | vercel/geist-font `main`, `OFL.txt` (license of the six faces above; identical bytes to `OFL.txt`) | — |
| `sheet-frame.content` | Reference `Template.pdf`, page content stream (object 10) without its two "PAGE. 1" labels (fill groups 1–12 of 20), `/CS14` → `/CS0`, `/GS11` and `/GS13` → `/GS0`, the `/OC /Pr12 BDC … EMC` wrapper dropped; the engine embeds it once per PDF as the sheet frame | `210d353e80c3817252aa238c6273514bd47ae66a026704a56e54884ec854ae11` |
| `JapanColor2001Coated.icc` | Adobe Japan Color 2001 Coated, extracted from the reference `Artwork.pdf` (object 17); identical in every reference PDF | `842bd0543ab1ddd8fe1dd154a3752b461a1589eb39b37a28dee764a319d7b333` |

Font weights are pinned against the reference samples — GeistMono-Bold matches the QR and sequential-number glyphs, Geist-Bold matches the sheet's "PAGE. n" label, both within 0.001 mm. Do not swap versions without re-running that comparison. The sheet frame was verified against `Template.pdf` within the same tolerance.
