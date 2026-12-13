/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

#![cfg(not(feature = "node"))]
mod escape;
mod export;
mod paniclog;
#[cfg(test)]
mod tests;
mod tools;
mod value_conversions;
mod vm;

pub use export::ExportedHandle;
pub use tools::LightVMTools;
