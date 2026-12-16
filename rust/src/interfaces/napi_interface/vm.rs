/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

#[cfg(not(target_arch = "wasm32"))]
use super::helpers::parse_paniclog;
use super::helpers::{into_napi_error, system_error};
use crate::interfaces::interface::LightVM;
use crate::types::{
  capability::Capability,
  compile_config::CompileConfig,
  file_type::FileType,
  js::{js_info_vm::JSInfoVM, js_module_versions::JSModuleVersions},
  security_config::SecurityConfig,
  target_arch::TargetArch,
  time_budget::TimeBudget,
  vmconfig::VmNapiConfig,
};
use napi::bindgen_prelude::*;
use napi_derive::napi;
use std::cell::RefCell;
use std::ptr;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[napi(js_name = "LightVM")]
pub struct NodeLightVM {
  pub(super) inner: RefCell<LightVM>,
  /// Events emitted while an operation runs are queued here and delivered
  /// after the VM borrow is released, so listeners may call back into the
  /// instance (for example `inspect()`) without tripping the napi borrow
  /// guard or the `RefCell`.
  pending_events: Arc<Mutex<Vec<(Arc<FunctionRef<String, ()>>, String)>>>,
  /// The env that owns the registered listener references. Set by `on`,
  /// where listeners are registered; a queued event only exists when a
  /// listener has been registered, so the env is always available then.
  listener_env: AtomicUsize,
}
#[napi]
impl NodeLightVM {
  #[napi(constructor)]
  pub fn napi_new(config: VmNapiConfig) -> Result<Self> {
    let runtime_config = config.runtime_config.unwrap_or_default();
    let error_options = config.error_options.unwrap_or_default();
    let security_config = config.security_config.unwrap_or_default();
    use crate::types::value::Value;
    use crate::types::vmstate::VmState;
    use ahash::AHashMap;
    use std::collections::HashSet;
    let mut caps_set = HashSet::new();
    if config.caps_raw.is_empty() {
      caps_set.insert(Capability::Observe);
    } else {
      for cap_num in config.caps_raw {
        match cap_num {
          0 => {
            caps_set.insert(Capability::Control);
          }
          1 => {
            caps_set.insert(Capability::Observe);
          }
          2 => {
            caps_set.insert(Capability::Debug);
          }
          3 => {
            caps_set.insert(Capability::Unsafe);
          }
          _ => {
            return Err(into_napi_error(system_error(format!(
              "Unknown capability: {}",
              cap_num
            ))));
          }
        }
      }
    }
    Ok(Self {
      inner: RefCell::new(LightVM {
        bytecode: Vec::new(),
        listeners: AHashMap::new(),
        caps: caps_set,
        should_halt: Arc::new(AtomicBool::new(false)),
        state: VmState::Idle,
        _outputs: Vec::new(),
        _last_value: Value::Undefined,
        functions: AHashMap::new(),
        exported: HashSet::new(),
        _imports: AHashMap::new(),
        last_run_options: None,
        max_io: security_config.max_io.unwrap_or(100) as usize,
        max_import: security_config.max_import.unwrap_or(3) as usize,
        max_alloc: security_config.max_alloc.unwrap_or(50) as usize,
        max_call: security_config.max_call.unwrap_or(200) as usize,
        max_jump: security_config.max_jump.unwrap_or(100) as usize,
        max_ticks: security_config.max_ticks.unwrap_or(1_000_000.0) as u64,
        max_stack_size: security_config.max_stack_size.unwrap_or(128) as usize,
        allowed_imports: security_config
          .allowed_imports
          .unwrap_or_else(|| vec!["math".into(), "time".into(), "utils".into()]),
        unsafe_mode: security_config.unsafe_mode.unwrap_or(false),
        time_budget: match security_config.time_budget {
          None | Some(serde_json::Value::Null) => TimeBudget::Cheap,
          Some(value) => match value.as_f64() {
            Some(0.0) => TimeBudget::Cheap,
            Some(1.0) => TimeBudget::Normal,
            Some(2.0) => TimeBudget::Expensive,
            _ => {
              return Err(into_napi_error(system_error(format!(
                "Unknown time budget: {}",
                value
              ))));
            }
          },
        },
        nightly: runtime_config.nightly.unwrap_or(false),
        backtrace: error_options.backtrace.unwrap_or(false),
        explain: error_options.explain.unwrap_or(false),
        hint: error_options.hint.unwrap_or(true),
        diagnostic_links: error_options.diagnostic_links.unwrap_or(true),
      }),
      pending_events: Arc::new(Mutex::new(Vec::new())),
      listener_env: AtomicUsize::new(0),
    })
  }
  #[napi(js_name = "setMaxIo")]
  pub fn set_max_io(&mut self, value: u32) -> Result<()> {
    self.inner.get_mut().max_io = value as usize;
    Ok(())
  }
  #[napi(js_name = "setMaxImport")]
  pub fn set_max_import(&mut self, value: u32) -> Result<()> {
    self.inner.get_mut().max_import = value as usize;
    Ok(())
  }
  #[napi(js_name = "setMaxAlloc")]
  pub fn set_max_alloc(&mut self, value: u32) -> Result<()> {
    self.inner.get_mut().max_alloc = value as usize;
    Ok(())
  }
  #[napi(js_name = "setMaxCall")]
  pub fn set_max_call(&mut self, value: u32) -> Result<()> {
    self.inner.get_mut().max_call = value as usize;
    Ok(())
  }
  #[napi(js_name = "setMaxJump")]
  pub fn set_max_jump(&mut self, value: u32) -> Result<()> {
    self.inner.get_mut().max_jump = value as usize;
    Ok(())
  }
  #[napi(js_name = "setMaxTicks")]
  pub fn set_max_ticks(&mut self, value: u32) -> Result<()> {
    self.inner.get_mut().max_ticks = value as u64;
    Ok(())
  }
  #[napi(js_name = "setMaxStackSize")]
  pub fn set_max_stack_size(&mut self, value: u32) -> Result<()> {
    self.inner.get_mut().max_stack_size = value as usize;
    Ok(())
  }
  #[napi(js_name = "setAllowedImports")]
  pub fn set_allowed_imports(&mut self, value: Vec<String>) -> Result<()> {
    self.inner.get_mut().allowed_imports = value;
    Ok(())
  }
  #[napi(js_name = "setTimeBudget")]
  pub fn set_time_budget(&mut self, value: u32) -> Result<()> {
    let budget = match value {
      0 => TimeBudget::Cheap,
      1 => TimeBudget::Normal,
      2 => TimeBudget::Expensive,
      _ => {
        return Err(into_napi_error(system_error(format!(
          "Unknown time budget: {}",
          value
        ))));
      }
    };
    self.inner.get_mut().time_budget = budget;
    Ok(())
  }
  #[napi(js_name = "withUnsafeMode")]
  pub fn with_unsafe_mode(&mut self, enabled: bool) -> Result<()> {
    self.inner.get_mut().unsafe_mode = enabled;
    Ok(())
  }
  #[napi(js_name = "withNightly")]
  pub fn with_nightly(&mut self, enabled: bool) -> Result<()> {
    self.inner.get_mut().nightly = enabled;
    Ok(())
  }
  #[napi(js_name = "withBacktrace")]
  pub fn with_backtrace(&mut self, enabled: bool) -> Result<()> {
    self.inner.get_mut().backtrace = enabled;
    Ok(())
  }
  #[napi(js_name = "withExplain")]
  pub fn with_explain(&mut self, enabled: bool) -> Result<()> {
    self.inner.get_mut().explain = enabled;
    Ok(())
  }
  #[napi(js_name = "withHint")]
  pub fn with_hint(&mut self, enabled: bool) -> Result<()> {
    self.inner.get_mut().hint = enabled;
    Ok(())
  }
  #[napi(js_name = "withDiagnosticLinks")]
  pub fn with_diagnostic_links(&mut self, enabled: bool) -> Result<()> {
    self.inner.get_mut().diagnostic_links = enabled;
    Ok(())
  }
  #[napi]
  pub fn info(&self) -> Result<JSInfoVM> {
    let info_vm = self
      .inner
      .try_borrow_mut()
      .map_err(|_| {
        into_napi_error(system_error(
          "The VM is already borrowing its state for another operation",
        ))
      })?
      .info_internal();
    Ok(JSInfoVM {
      name: info_vm.name,
      version: info_vm.version,
      latest_version: info_vm.latest_version,
      modules: JSModuleVersions {
        carzy: info_vm.modules.carzy,
        gazle: info_vm.modules.gazle,
        itme: info_vm.modules.itme,
        krates: info_vm.modules.krates,
        torja: info_vm.modules.torja,
        bluel: info_vm.modules.bluel,
        dying: info_vm.modules.dying,
        vmerror: info_vm.modules.vmerror,
      },
    })
  }
  #[napi]
  pub fn load(&mut self, source: String) -> Result<()> {
    self
      .inner
      .get_mut()
      .load_internal(source)
      .map_err(into_napi_error)
  }
  #[napi]
  pub fn run(&self) -> Result<serde_json::Value> {
    let primary = {
      let mut inner = self.inner.try_borrow_mut().map_err(|_| {
        into_napi_error(system_error(
          "The VM is already borrowing its state for another operation",
        ))
      })?;
      inner.run_internal(None).map_err(into_napi_error)
    };
    let listener = self.drain_events();
    let raw_json = self.resolve_listener_error(primary, listener)?;
    serde_json::from_str(&raw_json)
      .map_err(|e| into_napi_error(system_error(format!("Failed to parse VM result: {}", e))))
  }
  #[napi]
  pub fn compile(
    &self,
    target_arch: u32,
    file_type: u32,
    path: String,
  ) -> Result<serde_json::Value> {
    let arch = match target_arch {
      0 => TargetArch::AArch64,
      _ => {
        return Err(into_napi_error(system_error(format!(
          "Unknown target architecture: {}",
          target_arch
        ))));
      }
    };
    let ftype = match file_type {
      0 => FileType::Assembly,
      1 => FileType::Binary,
      _ => {
        return Err(into_napi_error(system_error(format!(
          "Unknown file type: {}",
          file_type
        ))));
      }
    };
    let config = CompileConfig {
      target_arch: arch,
      file_type: ftype,
      path: &path,
    };
    let primary = {
      let mut inner = self.inner.try_borrow_mut().map_err(|_| {
        into_napi_error(system_error(
          "The VM is already borrowing its state for another operation",
        ))
      })?;
      inner.compile_internal(config).map_err(into_napi_error)
    };
    let listener = self.drain_events();
    self.resolve_listener_error(primary, listener)?;
    let output_path = if matches!(ftype, FileType::Assembly) {
      if path.ends_with(".s") {
        path
      } else {
        format!("{}.s", path)
      }
    } else {
      path
    };
    Ok(serde_json::json!({
      "status": "success",
      "path": output_path
    }))
  }
  #[napi]
  pub fn provide(&mut self, name: String, value: serde_json::Value) -> Result<()> {
    self
      .inner
      .get_mut()
      .provide_internal(name.into(), value)
      .map_err(into_napi_error)
  }
  #[napi]
  pub fn inspect(&self) -> Result<serde_json::Value> {
    let json_str = match self
      .inner
      .borrow()
      .inspect_internal()
      .map_err(into_napi_error)
    {
      Ok(value) => value,
      Err(e) => return Err(e),
    };
    serde_json::from_str(&json_str).map_err(|e| {
      into_napi_error(system_error(format!(
        "Failed to parse inspect object: {}",
        e
      )))
    })
  }
  /// Returns persisted paniclog records.
  ///
  /// # Examples
  /// ```javascript
  /// const vm = new LightVM({ caps: [2] }); // Capability.Debug
  /// const records = vm.paniclog();
  /// ```
  #[cfg(not(target_arch = "wasm32"))]
  #[napi]
  pub fn paniclog(&self) -> Result<serde_json::Value> {
    let records = self
      .inner
      .borrow()
      .list_paniclog_internal()
      .map_err(into_napi_error)?;
    parse_paniclog(&records)
  }
  /// Clears all persisted paniclog records.
  ///
  /// # Examples
  /// ```javascript
  /// const vm = new LightVM({ caps: [2] }); // Capability.Debug
  /// vm.clearPaniclog();
  /// ```
  #[cfg(not(target_arch = "wasm32"))]
  #[napi(js_name = "clearPaniclog")]
  pub fn clear_paniclog(&self) -> Result<()> {
    self
      .inner
      .borrow()
      .clear_paniclog_internal()
      .map_err(into_napi_error)
  }
  #[napi]
  pub fn halt(&self) -> Result<()> {
    let primary = {
      let mut inner = self.inner.try_borrow_mut().map_err(|_| {
        into_napi_error(system_error(
          "The VM is already borrowing its state for another operation",
        ))
      })?;
      inner.halt_internal().map_err(into_napi_error)
    };
    let listener = self.drain_events();
    self.resolve_listener_error(primary, listener)
  }
  #[napi]
  pub fn on(&self, env: Env, event_type: u32, callback: Function<String, ()>) -> Result<()> {
    use crate::interfaces::interface::VmEventData;
    use crate::types::vmevent::VmEvent;
    let event = match event_type {
      0 => VmEvent::Tick,
      1 => VmEvent::Halt,
      2 => VmEvent::Panic,
      3 => VmEvent::Start,
      4 => VmEvent::Finish,
      _ => {
        return Err(into_napi_error(system_error(format!(
          "Unknown event: {}",
          event_type
        ))));
      }
    };
    let function_ref = Arc::new(callback.create_ref()?);
    self
      .listener_env
      .store(env.raw() as usize, Ordering::Relaxed);
    let pending_events = Arc::clone(&self.pending_events);
    let listener = Arc::clone(&function_ref);
    // The callback reference is owned by this registration; emitting queues
    // the event instead of calling into JavaScript while the VM state is
    // still borrowed. `drain_events` delivers it once the borrow is gone.
    self
      .inner
      .borrow_mut()
      .on_internal(event, move |data: &VmEventData| {
        let payload = serde_json::json!({
            "event": data.event,
            "payload": data.payload,
        })
        .to_string();
        pending_events
          .lock()
          .unwrap_or_else(|poisoned| poisoned.into_inner())
          .push((Arc::clone(&listener), payload));
      })
      .map_err(|e| into_napi_error(system_error(e)))?;
    Ok(())
  }
  #[napi]
  pub fn embedded(&self) -> Result<serde_json::Value> {
    let primary = (|| -> Result<serde_json::Value> {
      let mut inner = self.inner.try_borrow_mut().map_err(|_| {
        into_napi_error(system_error(
          "The VM is already borrowing its state for another operation",
        ))
      })?;
      inner.clear_outputs_internal().map_err(into_napi_error)?;
      let raw_result = inner
        .run_internal(Some(crate::types::value::RunOptions {
          capture_return: true,
          ..Default::default()
        }))
        .map_err(into_napi_error)?;
      let outputs = inner.get_outputs_internal().map_err(into_napi_error)?;
      let halted = inner.should_halt.load(std::sync::atomic::Ordering::Relaxed);
      drop(inner);
      let result: serde_json::Value = serde_json::from_str(&raw_result)
        .map_err(|error| into_napi_error(system_error(error.to_string())))?;
      let value = result
        .get("result")
        .filter(|result| result.get("defined").and_then(|defined| defined.as_bool()) == Some(true))
        .and_then(|result| result.get("value"))
        .cloned()
        .unwrap_or(serde_json::Value::Null);
      Ok(serde_json::json!({
        "value": value,
        "outputs": outputs,
        "halted": halted
      }))
    })();
    let listener = self.drain_events();
    self.resolve_listener_error(primary, listener)
  }
  #[napi(js_name = "callExport")]
  pub fn call_export(&self, name: String, args: serde_json::Value) -> Result<serde_json::Value> {
    let primary = (|| -> Result<serde_json::Value> {
      let mut inner = self.inner.try_borrow_mut().map_err(|_| {
        into_napi_error(system_error(
          "The VM is already borrowing its state for another operation",
        ))
      })?;
      let target_name = name.clone();
      let is_function = inner.functions.contains_key(target_name.as_str());
      if is_function {
        let raw_result = match inner
          .call_exported_internal(target_name, args)
          .map_err(into_napi_error)
        {
          Ok(value) => value,
          Err(e) => return Err(e),
        };
        let parsed: serde_json::Value = match serde_json::from_str(&raw_result).map_err(|e| {
          into_napi_error(system_error(format!(
            "Failed to parse export return: {}",
            e
          )))
        }) {
          Ok(value) => value,
          Err(e) => return Err(e),
        };
        if parsed["status"] == "success" {
          let result_payload = parsed
            .get("result")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
          if let Some(obj) = result_payload.as_object() {
            let defined = obj.get("defined").and_then(|v| v.as_bool()).unwrap_or(true);
            if defined {
              Ok(obj.get("value").cloned().unwrap_or(serde_json::Value::Null))
            } else {
              Ok(serde_json::Value::Null)
            }
          } else {
            Ok(result_payload)
          }
        } else {
          Err(into_napi_error(system_error(
            parsed["message"]
              .as_str()
              .unwrap_or("Unknown Error")
              .to_string(),
          )))
        }
      } else {
        let raw_result = match inner
          .var_exported_internal(target_name)
          .map_err(into_napi_error)
        {
          Ok(value) => value,
          Err(e) => return Err(e),
        };
        let parsed: serde_json::Value = match serde_json::from_str(&raw_result)
          .map_err(|e| into_napi_error(system_error(format!("Failed to parse variable: {}", e))))
        {
          Ok(value) => value,
          Err(e) => return Err(e),
        };
        if let Some(obj) = parsed.as_object() {
          let defined = obj.get("defined").and_then(|v| v.as_bool()).unwrap_or(true);
          if defined {
            Ok(obj.get("value").cloned().unwrap_or(serde_json::Value::Null))
          } else {
            Ok(serde_json::Value::Null)
          }
        } else {
          Ok(parsed)
        }
      }
    })();
    let listener = self.drain_events();
    self.resolve_listener_error(primary, listener)
  }
  #[napi(js_name = "blackBox")]
  pub fn napi_black_box(value: serde_json::Value) -> Result<serde_json::Value> {
    Ok(LightVM::black_box(value))
  }
  #[napi(js_name = "bench")]
  pub fn napi_bench(
    &self,
    name: String,
    setup: Function<(), Unknown<'_>>,
    f: Function<Unknown<'_>, Unknown<'_>>,
    bytes: Option<u32>,
    samples: Option<u32>,
    target_time: Option<u32>,
  ) -> Result<()> {
    if let Some(s) = samples {
      if s == 0 {
        return Err(into_napi_error(system_error(
          "Benchmark samples must be greater than zero",
        )));
      }
    }
    if let Some(t) = target_time {
      if t == 0 {
        return Err(into_napi_error(system_error(
          "Benchmark target_time must be greater than zero",
        )));
      }
    }
    let mut bench_obj = match self.inner.borrow().bench(&name).map_err(into_napi_error) {
      Ok(value) => value,
      Err(e) => return Err(e),
    };
    if let Some(b) = bytes {
      bench_obj = bench_obj.bytes(b as usize);
    }
    if let Some(s) = samples {
      bench_obj = bench_obj.samples(s as usize);
    }
    if let Some(t) = target_time {
      bench_obj = bench_obj.target_time(std::time::Duration::from_millis(t as u64));
    }
    let mut setup_error: Option<napi::Error> = None;
    let mut f_error: Option<napi::Error> = None;
    bench_obj.run(
      || match setup.call(()) {
        Ok(val) => Some(val),
        Err(e) => {
          if setup_error.is_none() {
            setup_error = Some(e);
          }
          None
        }
      },
      |state| {
        if let Some(value) = state {
          if let Err(e) = f.call(*value) {
            if f_error.is_none() {
              f_error = Some(e);
            }
          }
        }
      },
    );
    if let Some(e) = setup_error {
      return Err(into_napi_error(system_error(e.to_string())));
    }
    if let Some(e) = f_error {
      return Err(into_napi_error(system_error(e.to_string())));
    }
    Ok(())
  }
  #[napi(js_name = "optimizeBytecode")]
  pub fn napi_optimize_bytecode(
    &self,
    bytecode: serde_json::Value,
    max_io: Option<u32>,
    max_import: Option<u32>,
    max_alloc: Option<u32>,
    max_call: Option<u32>,
    max_jump: Option<u32>,
    max_ticks: Option<u32>,
    max_stack_size: Option<u32>,
    allowed_imports: Option<Vec<String>>,
    unsafe_mode: Option<bool>,
    nightly: Option<bool>,
    backtrace: Option<bool>,
    explain: Option<bool>,
    hint: Option<bool>,
  ) -> Result<serde_json::Value> {
    let is_max_io = max_io.unwrap_or(100) as usize;
    let is_max_import = max_import.unwrap_or(3) as usize;
    let is_max_alloc = max_alloc.unwrap_or(50) as usize;
    let is_max_call = max_call.unwrap_or(200) as usize;
    let is_max_jump = max_jump.unwrap_or(100) as usize;
    let is_max_ticks = max_ticks.unwrap_or(1_000_000) as u64;
    let is_max_stack_size = max_stack_size.unwrap_or(128) as usize;
    let is_allowed_imports =
      allowed_imports.unwrap_or_else(|| vec!["math".into(), "time".into(), "utils".into()]);
    let is_unsafe_mode = unsafe_mode.unwrap_or(false);
    let is_nightly = nightly.unwrap_or(false);
    let is_backtrace = backtrace.unwrap_or(false);
    let is_explain = explain.unwrap_or(false);
    let is_hint = hint.unwrap_or(true);
    let inner = self.inner.borrow();
    let mut vm_instance = LightVM::new_node(
      SecurityConfig {
        max_io: is_max_io,
        max_import: is_max_import,
        max_alloc: is_max_alloc,
        max_call: is_max_call,
        max_jump: is_max_jump,
        max_ticks: is_max_ticks,
        max_stack_size: is_max_stack_size,
        allowed_imports: is_allowed_imports,
        unsafe_mode: is_unsafe_mode,
        time_budget: inner.time_budget,
      },
      is_nightly,
      is_backtrace,
      is_explain,
      is_hint,
      inner.diagnostic_links,
    );
    vm_instance.caps = inner
      .caps
      .iter()
      .filter_map(|cap| match cap {
        Capability::Observe => Some(Capability::Observe),
        Capability::Control => Some(Capability::Control),
        Capability::Debug => Some(Capability::Debug),
        Capability::Unsafe => Some(Capability::Unsafe),
      })
      .collect();
    drop(inner);
    vm_instance
      .optimize_bytecode_typed(bytecode)
      .map_err(into_napi_error)
  }
  #[napi(js_name = "stringifyLtc")]
  pub fn napi_stringify_ltc(json: serde_json::Value) -> Result<String> {
    LightVM::stringify_ltc_internal(json).map_err(into_napi_error)
  }
  #[napi(js_name = "parseLtc")]
  pub fn napi_parse_ltc(code: String) -> Result<String> {
    LightVM::parse_ltc_internal(code).map_err(into_napi_error)
  }
  #[napi(js_name = "parseLtcArray")]
  pub fn napi_parse_ltc_array(code: String) -> Result<String> {
    LightVM::parse_ltc_array_internal(code).map_err(into_napi_error)
  }
}
/// Calls a listener while retaining whatever value it throws. `Function::call`
/// converts a thrown value through `Error::from(Unknown)`, and that conversion
/// rejects primitives on Node-API < 10, collapsing `throw "sentinel"` into
/// `InvalidArg: Create Error reference failed` and losing the value.
fn call_listener(function: &Function<String, ()>, env: &Env, payload: String) -> Result<()> {
  use napi::JsValue;
  use napi::sys;
  let env_raw = env.raw();
  let mut raw_this = ptr::null_mut();
  let mut raw_payload = ptr::null_mut();
  let mut raw_return = ptr::null_mut();
  unsafe {
    let status = sys::napi_get_undefined(env_raw, &mut raw_this);
    if status != sys::Status::napi_ok {
      return Err(Error::new(
        Status::from(status),
        "Get undefined value failed".to_owned(),
      ));
    }
    let status = sys::napi_create_string_utf8(
      env_raw,
      payload.as_ptr().cast(),
      payload.len() as isize,
      &mut raw_payload,
    );
    if status != sys::Status::napi_ok {
      return Err(Error::new(
        Status::from(status),
        "Create payload string failed".to_owned(),
      ));
    }
    let status = sys::napi_call_function(
      env_raw,
      raw_this,
      function.raw(),
      1,
      &raw_payload,
      &mut raw_return,
    );
    match status {
      sys::Status::napi_ok => Ok(()),
      sys::Status::napi_pending_exception => {
        let mut thrown = ptr::null_mut();
        assert_eq!(
          sys::napi_get_and_clear_last_exception(env_raw, &mut thrown),
          sys::Status::napi_ok
        );
        Err(Error::from_unknown_without_coercion(
          Unknown::from_raw_unchecked(env_raw, thrown),
        ))
      }
      other => Err(Error::new(
        Status::from(other),
        "Call listener failed".to_owned(),
      )),
    }
  }
}
impl NodeLightVM {
  /// Delivers queued listener events. The VM state borrow has already been
  /// released by the caller, so a listener may call back into this instance
  /// (`inspect()`, `info()`, ...) without tripping the napi borrow guard.
  fn drain_events(&self) -> Result<()> {
    let mut first_error = None;
    loop {
      let batch: Vec<(Arc<FunctionRef<String, ()>>, String)> = {
        let mut queue = self
          .pending_events
          .lock()
          .unwrap_or_else(|poisoned| poisoned.into_inner());
        if queue.is_empty() {
          break;
        }
        std::mem::take(&mut *queue)
      };
      // A queued event implies `on` ran, which stored the owning env.
      let env = Env::from_raw(self.listener_env.load(Ordering::Relaxed) as napi::sys::napi_env);
      for (callback, payload) in batch {
        let called = callback
          .borrow_back(&env)
          .and_then(|function| call_listener(&function, &env, payload));
        if let Err(error) = called
          && first_error.is_none()
        {
          first_error = Some(error);
        }
      }
    }
    match first_error {
      Some(error) => Err(error),
      None => Ok(()),
    }
  }
  /// Surfaces a listener exception raised while the operation ran. When the
  /// operation itself also failed, its error wins and the listener error is
  /// printed so neither failure is lost.
  ///
  /// The listener error is carried per-operation (returned by `drain_events`)
  /// rather than read from a shared slot, so a nested drained method cannot
  /// consume the error belonging to the operation that invoked it.
  ///
  /// When the operation succeeded, the retained thrown value is thrown here
  /// instead of being returned: the `#[napi]` wrapper converts a returned
  /// error through `JsError::into_value`, which only reuses the retained value
  /// when `napi_is_error` accepts it and would otherwise replace a thrown
  /// primitive with a synthesized `Error`. `ToNapiValue for JsError` hands the
  /// retained value back verbatim, and the returned `PendingException` error
  /// makes `throw_into` leave that pending exception untouched.
  fn resolve_listener_error<T>(&self, primary: Result<T>, listener: Result<()>) -> Result<T> {
    match (primary, listener) {
      (Ok(value), Ok(())) => Ok(value),
      (Err(primary_error), Ok(())) => Err(primary_error),
      (Ok(_), Err(listener_error)) => {
        // A listener error implies `on` ran, which stored the owning env.
        let env = Env::from_raw(self.listener_env.load(Ordering::Relaxed) as napi::sys::napi_env);
        if let Err(throw_error) = env.throw(JsError::from(listener_error)) {
          eprintln!("{}", throw_error);
        }
        Err(Error::new(
          Status::PendingException,
          "Listener threw while the operation succeeded",
        ))
      }
      (Err(primary_error), Err(listener_error)) => {
        eprintln!("{}", listener_error);
        Err(primary_error)
      }
    }
  }
}
