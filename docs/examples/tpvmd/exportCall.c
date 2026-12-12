LightVM *vm = lightvm_new(NULL);
lightvm_with_nightly(vm, true);
lightvm_load(vm, source); /* source contains ["export","add"] */
lightvm_run(vm, NULL);    /* executes the export opcode */

LightVMExport *add = lightvm_export(vm, "add");
char *out = lightvm_export_call(vm, add, "[5, 6]"); /* Control required */
printf("%s\n", out); /* the raw JSON result, 11 */
lightvm_string_free(out);
lightvm_export_free(add);  /* before lightvm_free */
lightvm_free(vm);
