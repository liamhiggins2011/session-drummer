# baseview (vendored)

From https://github.com/RustAudio/baseview at `9a0b42c09d712777b2edb4c5e0cb6baf21e988f0`,
MIT or Apache-2.0. The examples are left out.

One change, in `src/gl/macos.rs`: when macOS has no hardware OpenGL, ask again
without `NSOpenGLPFAAccelerated` and use Apple's software renderer. Before,
opening the plug-in window crashed the DAW.
