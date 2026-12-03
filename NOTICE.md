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
