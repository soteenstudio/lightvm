static void on_event(const char *event, const char *payload, void *user_data) {
  printf("%s %s\n", event, payload);
}

lightvm_on(vm, LIGHTVM_EVENT_START, on_event, NULL);
