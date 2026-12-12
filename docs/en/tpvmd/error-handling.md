# Error Handling
The API signals failure with `NULL` or `LIGHTVM_ERR` and explains it through `lightvm_last_error()`, which returns the message of the last failed call **on the calling thread**. The slot is thread-local, so always read it on the thread that made the call. The message is also mirrored to stderr, which is convenient during bring-up and can be silenced by your wrapper.

Three properties matter for a binding author:

*   **Panic containment.** Every entry point runs your body inside a panic guard. A Rust panic never unwinds across the FFI boundary into your language; it is caught and converted into a `NULL` return with the message `Panic caught at the C ABI boundary`.
*   **Error codes.** Messages carry stable identifiers such as `LVM007` that you can match on instead of parsing prose. See the error code reference, for example [LVM007](/api-reference/error-codes/lvm007-code).
*   **Chain integrity.** When a chained call fails, `lightvm_last_error()` keeps the original failing message; a `NULL` that travels through further chained calls does not overwrite it.

The idiomatic wrapper looks like this: check the return value, fetch `lightvm_last_error()`, copy the message into a freshly allocated native string, and raise your language's native exception or error value from it. Never let the borrowed error pointer escape your wrapper.

::: tip
Copy the error message before making any other API call on the same thread: the next failing call reuses the thread-local slot.
:::
