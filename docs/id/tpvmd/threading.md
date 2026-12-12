# Model Threading
Slot error bersifat *thread-local*, satu-satunya jaminan lintas-*thread* yang diberikan ABI. Pustaka tidak menyerialisasi akses ke handle untuk Anda. Sebagai penulis distribusi, adopsi aturan berikut dan dokumentasikan di pembungkus Anda:

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:fc7d84b5ce52ddf9b80922a6627daa4d899d334b0468ea3c7f2ce78658b1aed1 -->

*   Berikan setiap `LightVM *` satu *thread* pemilik tunggal. Jika Anda harus membagikannya, bungkus setiap panggilan dalam disiplin penguncian eksternal bahasa Anda.
*   Baca `lightvm_last_error()` pada *thread* yang gagal, segera setelah panggilan gagal, sebelum panggilan API lain pada *thread* itu.
*   Callback berjalan pada *thread* yang melakukan panggilan yang memicunya, bukan pada *thread* pendengar khusus. Jangan panggil `lightvm_halt` dari dalam callback. Anda bertanggung jawab menggunakan `user_data` dengan aman di dalam callback. Halt hanya membutuhkan kapabilitas `Unsafe`; `unsafe_mode` tidak diperlukan.
*   Jangan lepaskan handle dari *thread* berbeda selagi *thread* lain mungkin masih mengeksekusi di dalamnya.

<!-- /coderabbit-ai-generated:v1 -->

::: warning
ABI C tidak melakukan penguncian internal apa pun di sekitar operasi handle. Panggilan bersamaan ke satu handle adalah *data race*, bukan antrean yang diserialisasi.
:::
