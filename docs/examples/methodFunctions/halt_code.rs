use lightvm::LightVM;
use lightvm::types::{capability::Capability, vmconfig::VmConfig};

fn main() {
  let mut vm = LightVM::new(VmConfig {
    caps: vec![Capability::Unsafe, Capability::Control],
    ..Default::default()
  });

  vm.load(r#"[["stop"]]"#);
  vm.halt();
  vm.run(None); // starts, but stops before executing any bytecode

  println!("The VM has been terminated.");
}
