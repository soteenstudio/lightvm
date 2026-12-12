import { execSync } from 'child_process';

function runCommand(command) {
  try {
    console.log(`Running: ${command}`);
    execSync(command, { stdio: 'inherit' });
  } catch (error) {
    console.error(`Error executing: ${command}`);
    process.exit(1);
  }
}

console.log('Starting Rust tests...');

runCommand('cargo test --locked');
runCommand('cargo test --features node --locked');
runCommand('cargo test --features wasm --locked');

console.log('All Rust tests passed successfully!');
