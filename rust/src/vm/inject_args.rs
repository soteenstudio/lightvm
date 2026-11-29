/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use crate::types::value::{FuncMetadata, RunOptions, Value};
use ahash::AHashMap;
use smol_str::SmolStr;
#[cold]
pub fn inject_args(
  vars: &mut [Value],
  functions: &AHashMap<SmolStr, FuncMetadata>,
  options: &Option<RunOptions>,
  _current_ip: usize,
) {
  if let Some(opts) = options
    && let Some(entry_ip) = opts.entry
    && let Some(fn_meta) = functions.values().find(|f| f.start == entry_ip)
    && let Some(symbol_table) = opts.symbol_table.as_ref()
  {
    let params_to_fill = (fn_meta.params_count as usize).min(fn_meta.param_names.len());
    for i in 0..params_to_fill {
      if let Some(name) = fn_meta.param_names.get(i)
        && let Some(&idx) = symbol_table.get(name)
        && idx < vars.len()
      {
        vars[idx] = opts.args.get(i).cloned().unwrap_or(Value::Undefined);
      }
    }
  }
}
