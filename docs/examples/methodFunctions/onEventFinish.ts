import { Capability, LightVM, VMEvent } from 'lightvm';

const vm = new LightVM({ caps: [Capability.Control] });

// Listeners run asynchronously, so keep the process alive until it fires.
const keepAlive = setTimeout(() => {
  console.error('Event listener never ran');
  process.exit(1);
}, 1000);

vm.on(VMEvent.Finish, (data) => {
  clearTimeout(keepAlive);
  console.log('Event: ', data.event);
  console.log('Payload: ', data.payload);
});
vm.load('[["stop"]]');
vm.run();
