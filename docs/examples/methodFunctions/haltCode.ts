import { Capability, LightVM } from 'lightvm';

const vm = new LightVM({
  caps: [Capability.Unsafe, Capability.Control],
});

vm.load('[["stop"]]');
vm.halt();
vm.run(); // starts, but stops before executing any bytecode

console.log('The VM has been terminated.');
