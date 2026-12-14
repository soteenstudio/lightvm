use lightvm::LightVM;
use lightvm::types::{capability::Capability, vmconfig::VmConfig};

fn main() {
  let mut vm = LightVM::new(VmConfig {
    caps: vec![Capability::Unsafe, Capability::Control],
    ..Default::default()
  });

  vm.load(r#"[["stop"]]"#);
  vm.halt();
  vm.run(None); // will not be executed

  println!("The VM has been terminated.");
}
