import { Capability, LightVM, VMEvent } from 'lightvm';

const vm = new LightVM({ caps: [Capability.Control] });

vm.on(VMEvent.Tick, (data) => {
  console.log('Event: ', data.event);
  console.log('Payload: ', data.payload);
});
vm.load('[["stop"]]');
vm.run();
