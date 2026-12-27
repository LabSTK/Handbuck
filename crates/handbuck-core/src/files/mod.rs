//! `Files`: the only way the core reaches a file. Built in P03.
//!
//! This is the one module of the core that may name the file system, the network or another
//! program; the layer check of `cargo xtask check` fails on each anywhere else in the core,
//! however it is spelled, and on the methods of a path that read the disk (`exists`,
//! `metadata`, `read_dir` and the like), whatever they are called on.
