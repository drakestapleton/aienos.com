# Living Horizons

The full-size images in `public/assets/` are unchanged first frames from the Living Horizons studies in `aienos.com` at `4c94a2d403d957083b2dcf10983a689c2fc957ff`, under `experiments/horizons/posters/`. Compare against `experiments/horizons/posters.sha256` at that revision. The browser crops the originals around their centers. All images are decorative and all information remains in the page text. For phones the `-small.webp` versions use the same frame encoded with `cwebp -resize 576 0 -m 6 -q 78`.

| Site asset | Original | SHA-256 |
| --- | --- | --- |
| horizon-binary.webp | sky0.webp | `f33495a2c9ed4bbd56c60d8baf791756fd36a084ae4787eda72e51bdfc6ec8f7` |
| horizon-omega.webp | star10.webp | `d068e53d9ff9d4b6ca221fb9d274827f837ab562e1673186c58b5668ea89407c` |
| horizon-rings.webp | sky6.webp | `b09882f95447cccf95ab3c9d239d1cc9d015cf8947df1edf47a035634c44d1a0` |
| horizon-field.webp | sky3.webp | `5427617afbb83a190328c58bdb01c7df68db622ebbd727c6926087c81ee78d31` |
| horizon-aurora.webp | sky5.webp | `09d45622ff1ad167d84bce2053d741a97d840e6e02506d3b7a9de6f2aa84e995` |
| horizon-weave.webp | star13.webp | `44dc0dc1a4fa753d8514f8ddcffd48de62c4cf004d366338394a8fa37d0c6e00` |
| horizon-atom.webp | star11.webp | `9d90a6c8e9bce540bd76042dea6eadb91cdf92e3f78a5dbe59499e0da539202a` |

The shared stylesheet comes from `om/site/horizon.om`. The home page uses one WebGL 2 surface. The poster remains available during startup, when WebGL is unavailable, on context loss and when reduced motion is set at load. The pause control freezes the current frame. Droids uses three rotating solids built from triangular faces, with a separate pause control.

`om/site/orbit.om` integrates two orders of light paths at build time. It uses the isolated-shadow calculation in the Living Horizons study above. The browser looks up those paths in a 161 by 193 texture. The orbit and combined background are illustrative. Each shadow is modeled independently.

## The local Aien guide

`om/site/guide-model.om` trains a topic classifier during the site build. Each topic has six labeled, space-separated examples delimited by vertical bars. Each word counts at most once per example. The model learns smoothed log-odds increments relative to an unseen word, discounts words that occur across multiple topics and quantizes the result to integer weights.

`om/site/guide-simd.om` adapts the first-party Omega Verdant emitter at `fd32bdff1109ef19595811c71d338b85a26379d0`. The browser loads a same-origin worker containing the vocabulary, weights and an import-free WebAssembly SIMD module. It uses Verdant’s signed 8-bit dot product for each topic. The browser creates the binary word vector, ranks the scores and displays a written answer with a link. Ambiguous scores offer a choice. Unknown subjects and browsers without SIMD have manual paths. This is a retrieval model with a fixed English vocabulary. It cannot generate free-form responses, read private work or fetch current status.

`om/site/guide.om` pairs each row with a title, source path, explanation, two follow-ups, arrival tip and link label. Keep its row order aligned with the training labels. The fragment `#aien-guide` carries the tour across pages without passing the visitor’s question. No prompt or chat history goes into the URL or browser storage. The optional workbench at `/aien/?view=workbench` opens the separate particle stream. Navigation still needs access to the destination page.

Use the usual native site build and the HTTP and Chrome gates. The Chrome test disconnects the browser after loading the model and exercises installation, a follow-up, Droids and an unrelated request. For the moving sky, also use a WebGL-enabled browser and verify that the pause control, reduced motion, context loss and resize work.
