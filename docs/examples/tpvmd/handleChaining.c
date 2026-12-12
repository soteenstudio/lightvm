LightVM *vm = lightvm_new(NULL); /* NULL uses lightvm_config_default() */
if (vm == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  return 1;
}
/* Setters return the same handle, or NULL when the value is rejected. */
if (lightvm_set_max_ticks(vm, 1000) == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
lightvm_with_nightly(vm, true);
lightvm_free(vm);
