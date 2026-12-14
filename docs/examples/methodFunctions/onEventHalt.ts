import { Capability, LightVM, VMEvent } from 'lightvm';

const vm = new LightVM({ caps: [Capability.Unsafe] });

vm.on(VMEvent.Halt, (data) => {
  console.log('Event: ', data.event);
  console.log('Payload: ', data.payload);
});
vm.halt();
