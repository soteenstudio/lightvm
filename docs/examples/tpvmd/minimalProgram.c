LightVMCapability caps[] = { LIGHTVM_CAPABILITY_OBSERVE, LIGHTVM_CAPABILITY_CONTROL };
LightVMConfig config = lightvm_config_default();
config.caps = caps;
config.caps_len = 2; /* inspect needs Observe, run needs Control */
LightVM *vm = lightvm_new(&config);
if (vm == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  return 1;
}
if (lightvm_load(vm, "[[\"push\",42],[\"stop\"]]") == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
LightVMRunOptions options = { .capture_return = true };
char *result = lightvm_run(vm, &options);
if (result == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
printf("%s\n", result); /* JSON, includes 42 */
lightvm_string_free(result);
char *state = lightvm_inspect(vm);
if (state == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
printf("%s\n", state); /* state and outputs */
lightvm_string_free(state);
lightvm_free(vm);
