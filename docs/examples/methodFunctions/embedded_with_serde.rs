use lightvm::LightVM;
use lightvm::types::{capability::Capability, vmconfig::VmConfig};

fn main() {
  let mut vm = LightVM::new(VmConfig {
    caps: vec![Capability::Control, Capability::Observe],
    ..Default::default()
  });

  let raw = serde_json::json!([
    ["push", 42],
    ["stop"]
  ]);

  // Not optimized: the dead-store pass would drop the value embedded() returns.
  vm.load(raw);

  let result = vm.embedded();

  println!("value: {}", result["value"]);
  println!("outputs: {}", result["outputs"]);
  println!("halted: {}", result["halted"]);
}
