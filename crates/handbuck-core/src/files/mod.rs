//! `Files`: the only way the core reaches a file. Built in P03.
//!
//! This is the one module of the core that may name the file system or the network; the layer
//! check of `cargo xtask check` fails on either anywhere else in the core.
