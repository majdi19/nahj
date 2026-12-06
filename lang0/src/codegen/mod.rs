//! Code generators (spikes). Backends: Arduino C++ for PlatformIO, and Python 3.

#[cfg(feature = "codegen-arduino")]
pub mod arduino;
#[cfg(feature = "codegen-python")]
pub mod python;
