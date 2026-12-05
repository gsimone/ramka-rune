# NOTICE

ramka-rune is a Rust port of **ramka** — "Unstyled, accessible image gallery primitives for React" — by
Artur Bień.

- Upstream: https://github.com/arturbien/ramka (homepage https://ramka.dev)
- Ported from commit `de54cacf5ce08cea3044970cefc5a54be62bfae5`
- License: MIT, Copyright (c) 2026 Artur Bień

The crates `ramka-core` and `ramka` contain line-for-line Rust ports of ramka's TypeScript sources
(`packages/ramka/src/lightbox/`); `ramka-demo` ports the ramka.dev homepage demo (`apps/docs/`) and ships its
photographs (`demo/assets/`, from `apps/docs/app/_assets/photos/`). Source files cite the ramka file and lines
they port. Everything else is Copyright (c) 2026 Gianmarco Simone, MIT (see `LICENSE`).

ramka-rune builds on the Rune UI framework (https://github.com/anomalyco/rune), consumed as a git dependency.
The demo's GitHub mark is ramka.dev's (`apps/docs/app/_components/github-icon.tsx`); GitHub's logo is a
trademark of GitHub, Inc.

## ramka license

```text
MIT License

Copyright (c) 2026 Artur Bień

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Lucide icons

`demo/src/icons.rs` carries the path data of these Lucide icons (lucide-react / lucide-static 1.73.0, the set
ramka.dev uses): `x`, `zoom-in`, `zoom-out`, `gallery-horizontal`, `rectangle-horizontal`, `moon`, `sun`.
Lucide is ISC licensed; `moon`, `x`, `zoom-in` and `zoom-out` derive from Feather (MIT).

```text
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

```text
The MIT License (MIT) (for the Feather-derived icons above)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
