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

The shared stylesheet comes from `om/site/horizon.om`. `om/site/floor.om` owns the home page. The home page pause control is local to the page. Reduced motion suppresses the moving scene on first paint. The original looping effects take 1.18 times as long per cycle, with their relative phases preserved.
