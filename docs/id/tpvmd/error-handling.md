# Penanganan Error
API menandai kegagalan dengan `NULL` atau `LIGHTVM_ERR` dan menjelaskannya lewat `lightvm_last_error()`, yang mengembalikan pesan panggilan gagal terakhir **pada *thread* pemanggil**. Slot ini bersifat *thread-local*, jadi selalu baca pada *thread* yang melakukan panggilan. Pesan juga dicerminkan ke stderr, yang nyaman saat tahap awal dan bisa dibungkam oleh pembungkus Anda.

Tiga hal berikut penting bagi penulis binding:

*   **Penahanan panic.** Setiap titik masuk menjalankan badan Anda di dalam penjaga panic. Panic Rust tidak pernah mengurai melewati batas FFI ke bahasa Anda; panic ditangkap dan dikonversi menjadi pengembalian `NULL` dengan pesan `Panic caught at the C ABI boundary`.
*   **Kode error.** Pesan membawa identifikator stabil seperti `LVM007` yang bisa Anda cocokkan tanpa mengurai teks. Lihat referensi kode error, misalnya [LVM007](/id/api-reference/error-codes/lvm007-code).
*   **Integritas rantai.** Ketika panggilan berantai gagal, `lightvm_last_error()` mempertahankan pesan kegagalan aslinya; `NULL` yang berlanjut melalui panggilan berantai selanjutnya tidak menimpanya.

Idiom pembungkusnya seperti ini: periksa nilai kembalian, ambil `lightvm_last_error()`, salin pesan ke string native yang baru dialokasikan, lalu lemparkan *exception* atau nilai error native bahasa Anda darinya. Jangan pernah biarkan pointer error yang dipinjam itu lolos dari pembungkus Anda.

::: tip
Salin pesan error sebelum melakukan panggilan API lain pada *thread* yang sama: panggilan gagal berikutnya memakai ulang slot *thread-local* itu.
:::
