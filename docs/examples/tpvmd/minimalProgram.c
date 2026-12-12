LightVM *vm = lightvm_new(NULL);
if (lightvm_load(vm, "[[\"push\",42],[\"stop\"]]") == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
LightVMRunOptions options = { .capture_return = true };
char *result = lightvm_run(vm, &options);
if (result != NULL) {
  printf("%s\n", result); /* JSON, includes 42 */
  lightvm_string_free(result);
}
char *state = lightvm_inspect(vm);
lightvm_string_free(state);
lightvm_free(vm);
