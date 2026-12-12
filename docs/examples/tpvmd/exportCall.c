LightVMCapability caps[] = { LIGHTVM_CAPABILITY_OBSERVE, LIGHTVM_CAPABILITY_CONTROL };
LightVMConfig config = lightvm_config_default();
config.caps = caps;
config.caps_len = 2;
LightVM *vm = lightvm_new(&config);
if (vm == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  return 1;
}
if (lightvm_with_nightly(vm, true) == NULL ||
    lightvm_load(vm, source) == NULL) { /* source contains ["export","add"] */
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
char *ran = lightvm_run(vm, NULL); /* executes the export opcode */
if (ran == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
lightvm_string_free(ran);

LightVMExport *add = lightvm_export(vm, "add");
if (add == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
char *out = lightvm_export_call(vm, add, "[5, 6]"); /* Control required */
if (out == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_export_free(add);
  lightvm_free(vm);
  return 1;
}
printf("%s\n", out); /* the raw JSON result, 11 */
lightvm_string_free(out);
lightvm_export_free(add); /* before lightvm_free */
lightvm_free(vm);
