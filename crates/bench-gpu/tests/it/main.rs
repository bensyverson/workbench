//! One integration-test binary for the crate: each file beside this one is a module. To add a test
//! file, put it here and add `mod <name>;` below.

mod accumulate;
mod aggregates;
mod common;
mod compare;
mod cost;
mod csg_probe;
mod data_textures;
mod emit;
mod frame;
mod generated;
mod guards;
mod indexed;
mod lir_interp;
mod names;
mod numeric_kit;
mod proof;
mod refusals;
mod review60f;
mod review64_agg;
mod review64_divfix;
mod review64_gpu;
mod review64_listfuzz;
mod review64_lists;
mod roots_refusal;
mod scalar;
mod shade;
mod space;
mod swirl;
mod textures;
mod verifier;
