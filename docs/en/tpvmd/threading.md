# Threading Model
The error slot is thread-local, which is the only cross-thread guarantee the ABI makes. The library does not serialize access to a handle for you. As a distribution author, adopt these rules and document them in your wrapper:

*   Give each `LightVM *` a single owning thread. If you must share it, wrap every call in your language's external-locking discipline.
*   Read `lightvm_last_error()` on the thread that failed, immediately after the failing call, before any other API call on that thread.
*   Callbacks run on the thread that performs the call emitting them, not on a dedicated listener thread; `lightvm_halt` from inside a callback only requests the `Halt` event for a VM created with `unsafe_mode` that grants `Unsafe`. `user_data` is your responsibility to make safe across that boundary.
*   Do not free a handle from a different thread while another thread may still be executing inside it.

::: warning
The C ABI performs no internal locking around handle operations. Concurrent calls into one handle are a data race, not a serialized queue.
:::
