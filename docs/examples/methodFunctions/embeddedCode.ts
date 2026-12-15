import { Capability, LightVM } from 'lightvm';

const vm = new LightVM({ caps: [Capability.Control, Capability.Observe] });

const raw = [['push', 42], ['stop']];

// Not optimized: the dead-store pass would drop the value embedded() returns.
vm.load(JSON.stringify(raw));

const result = vm.embedded();

console.log(result);
