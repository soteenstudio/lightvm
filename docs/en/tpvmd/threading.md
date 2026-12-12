# Threading Model
The error slot is thread-local, which is the only cross-thread guarantee the ABI makes. The library does not serialize access to a handle for you. As a distribution author, adopt these rules and document them in your wrapper:

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:a1e2a041e7b028bc5bfc4ab00e12a94ce4ec6666061966a222f5cda73eccce01 -->

*   Give each `LightVM *` a single owning thread. If you must share it, wrap every call in your language's external-locking discipline.
*   Read `lightvm_last_error()` on the thread that failed, immediately after the failing call, before any other API call on that thread.
*   Callbacks run on the thread that performs the call emitting them, not on a dedicated listener thread. Do not call `lightvm_halt` from a callback. You are responsible for using `user_data` safely in the callback. Halt requires only the `Unsafe` capability; `unsafe_mode` is not required.
*   Do not free a handle from a different thread while another thread may still be executing inside it.

<!-- /coderabbit-ai-generated:v1 -->

::: warning
The C ABI performs no internal locking around handle operations. Concurrent calls into one handle are a data race, not a serialized queue.
:::
