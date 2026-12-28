# Third-party notices

Session Drummer is GPL-3.0-or-later. It includes or is built from the work
below; the original notices are kept here. (The built-in drum recordings are
credited separately in CREDITS.txt.)

## Groove MIDI Dataset (CC BY 4.0)

The timing and accent tables in `src/pocket.rs` are measured from the Groove
MIDI Dataset by Jon Gillick, Adam Roberts, Jesse Engel, Mohammad Norouzi and
David Bamman (Google Magenta), https://magenta.tensorflow.org/datasets/groove,
licensed under Creative Commons Attribution 4.0
(https://creativecommons.org/licenses/by/4.0/). Changed: reduced to per-genre
statistics by `tools/gmd_pockets.py`; no MIDI from the dataset is included.

The amounts of variation and accent in `src/natural.rs` are tuned against
figures measured from the same dataset.

## Versilian Community Sample Library (CC0 1.0)

The clap, tambourine, shaker and conga recordings in `assets/perc` come from
VCSL by Versilian Studios, https://github.com/sgossner/VCSL, dedicated to the
public domain under CC0 1.0 (`assets/perc/LICENSE-CC0-1.0.txt`). Trimmed,
filtered and levelled by `tools/make-perc.py`.

## Airwindows Tape (MIT)

Copyright (c) 2016, 2018 Chris Johnson (airwindows)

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

## RealFFT and RustFFT (MIT)

"Listen to a song" computes its spectra with RealFFT
(https://github.com/HEnquist/realfft, MIT) on RustFFT
(https://github.com/ejmahler/RustFFT, MIT OR Apache-2.0, used under MIT).
Their helper crates (primal-check, strength_reduce, transpose, num-complex,
num-traits, num-integer) are MIT OR Apache-2.0, also used under MIT.

Copyright (c) 2020 Henrik Enquist and RealFFT contributors
Copyright (c) 2015 The RustFFT Developers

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

## nih-plug (ISC)

The plug-in framework, from https://github.com/robbert-vdh/nih-plug (with two
small fixes, see `vendor/nih_plug/PATCHED.md`).

ISC License

Copyright (c) 2022-2024 Robbert van der Helm

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY
AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM
LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR
OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
PERFORMANCE OF THIS SOFTWARE.
