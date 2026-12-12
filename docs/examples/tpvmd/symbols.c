/* Errors and memory */
const char *lightvm_last_error(void);
void lightvm_string_free(char *text);

/* Lifecycle */
LightVMConfig lightvm_config_default(void);
LightVM *lightvm_new(const LightVMConfig *config);
void lightvm_free(LightVM *vm);

/* Chainable setters: return the same handle, or NULL on error */
LightVM *lightvm_set_max_io(LightVM *vm, size_t value);
LightVM *lightvm_set_max_import(LightVM *vm, size_t value);
LightVM *lightvm_set_max_alloc(LightVM *vm, size_t value);
LightVM *lightvm_set_max_call(LightVM *vm, size_t value);
LightVM *lightvm_set_max_jump(LightVM *vm, size_t value);
LightVM *lightvm_set_max_ticks(LightVM *vm, uint64_t value);
LightVM *lightvm_set_max_stack_size(LightVM *vm, size_t value);
LightVM *lightvm_set_allowed_imports(LightVM *vm, const char *json_array);
LightVM *lightvm_set_time_budget(LightVM *vm, int budget);
LightVM *lightvm_with_unsafe_mode(LightVM *vm, bool enabled);
LightVM *lightvm_with_nightly(LightVM *vm, bool enabled);
LightVM *lightvm_with_backtrace(LightVM *vm, bool enabled);
LightVM *lightvm_with_explain(LightVM *vm, bool enabled);
LightVM *lightvm_with_hint(LightVM *vm, bool enabled);
LightVM *lightvm_with_diagnostic_links(LightVM *vm, bool enabled);

/* Execution */
LightVM *lightvm_load(LightVM *vm, const char *source);
LightVM *lightvm_provide(LightVM *vm, const char *name, const char *value_json);
LightVM *lightvm_provide_object(LightVM *vm, const char *json_object);
LightVM *lightvm_on(LightVM *vm, int event, lightvm_event_cb callback, void *user_data);
char *lightvm_run(LightVM *vm, const LightVMRunOptions *options);
char *lightvm_inspect(LightVM *vm);
char *lightvm_embedded(LightVM *vm);
char *lightvm_paniclog(LightVM *vm);
int lightvm_clear_paniclog(LightVM *vm);
void lightvm_halt(LightVM *vm);
char *lightvm_info(LightVM *vm); /* unavailable with the wasm feature */
LightVMCompileConfig lightvm_compile_config_default(void);
char *lightvm_compile(LightVM *vm, const LightVMCompileConfig *config);

/* Exports: the handle stores the name, the kind is resolved against the vm */
LightVMExport *lightvm_export(LightVM *vm, const char *name);
int lightvm_export_is_function(LightVM *vm, const LightVMExport *handle);
char *lightvm_export_call(LightVM *vm, const LightVMExport *handle, const char *args_json);
void lightvm_export_free(LightVMExport *handle);

/* LTC tools */
char *lightvm_tools_optimize_bytecode(LightVM *vm, const char *input);
char *lightvm_tools_stringify_ltc(const char *input);
char *lightvm_tools_parse_ltc(const char *code);
char *lightvm_tools_parse_ltc_array(const char *code);
