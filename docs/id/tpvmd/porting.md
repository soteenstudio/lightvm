# Resep Porting
Port yang berfungsi mengikuti urutan yang sama terlepas dari bahasa target:

1.  Unduh arsip TPVMD untuk platform Anda dari tab [Releases](https://github.com/soteenstudio/lightvm/releases) dan ekstrak di samping sumber pembungkus Anda; arsip itu sudah memasangkan pustaka bersama `include/lightvm.h`.
2.  Hasilkan binding dari header dengan generator ekosistem Anda (bindgen dan c2ffi adalah pilihan umum), atau tulis blok `extern` dengan tangan; header cukup kecil untuk ditranskripsi dengan setia.
3.  Bungkus `LightVM *` dalam tipe handle native yang destrukturnya memanggil `lightvm_free`, dan lakukan hal yang sama untuk `LightVMExport *` dengan `lightvm_export_free` yang didaftarkan sebelum pemutusan VM.
4.  Petakan setiap pengembalian `NULL` atau `LIGHTVM_ERR` ke error native yang dilemparkan dari `lightvm_last_error()`, menyalin pesan keluar dari buffer yang dipinjam.
5.  Jembatani JSON dengan pustaka JSON bahasa Anda di kedua arah; jangan pernah merakit atau mengurai *payload* VM dengan penggabungan string.
6.  Ekspos preset kapabilitas saat konstruksi, karena set kapabilitas tidak bisa dilebarkan setelah `lightvm_new`.
7.  Sediakan API registrasi event yang mengemas *closure* di balik fungsi C plus `user_data`, dan dokumentasikan aturan tanpa-reentran.
8.  Jalankan suite konformansi terhadap header: handle null, nilai yang ditolak, JSON buruk, kapabilitas yang hilang, *setter* berantai, pengiriman event, panggilan ekspor dengan dan tanpa mode nightly, serta penahanan panic.
9.  Periksa keberadaan simbol saat memuat dan sematkan pembungkus ke versi pustaka persis yang digunakannya untuk membangun.

Pembungkus Python minimal dengan `ctypes` menunjukkan bentuk yang dituju setiap port:

::: code-group

<<< @/examples/tpvmd/pythonWrapper.py{python:line-numbers}[Pembungkus Python]

:::

::: tip
Pertahankan pembungkus tetap tipis: setiap aturan di atas diverifikasi oleh suite konformansi di langkah 8, jadi lebih baik gagal dengan jelas saat *bind* daripada mengarang jalur cadangan.
:::
