# Model Threading
Slot error bersifat *thread-local*, satu-satunya jaminan lintas-*thread* yang diberikan ABI. Pustaka tidak menyerialisasi akses ke handle untuk Anda. Sebagai penulis distribusi, adopsi aturan berikut dan dokumentasikan di pembungkus Anda:

*   Berikan setiap `LightVM *` satu *thread* pemilik tunggal. Jika Anda harus membagikannya, bungkus setiap panggilan dalam disiplin penguncian eksternal bahasa Anda.
*   Baca `lightvm_last_error()` pada *thread* yang gagal, segera setelah panggilan gagal, sebelum panggilan API lain pada *thread* itu.
*   Callback berjalan pada *thread* yang melakukan panggilan yang memancarkannya, bukan pada *thread* pendengar khusus; `lightvm_halt` dari dalam callback hanya meminta event `Halt` untuk VM yang dibuat dengan `unsafe_mode` yang memberikan `Unsafe`. `user_data` adalah tanggung jawab Anda untuk membuatnya aman di batas tersebut.
*   Jangan lepaskan handle dari *thread* berbeda selagi *thread* lain mungkin masih mengeksekusi di dalamnya.

::: warning
ABI C tidak melakukan penguncian internal apa pun di sekitar operasi handle. Panggilan bersamaan ke satu handle adalah *data race*, bukan antrean yang diserialisasi.
:::
