# Siklus Eksekusi

## Memuat Dan Menjalankan
Load menerima bytecode sebagai teks array JSON, run mengeksekusinya dan mengembalikan hasil sebagai teks JSON, dan keduanya bisa dirantai. Program minimal:

::: code-group

<<< @/examples/tpvmd/minimalProgram.c{c:line-numbers}[Program Minimal]

:::

Pointer options `NULL` berarti memakai nilai bawaan. Panggilan sekitar melengkapi siklusnya: `lightvm_provide` dan `lightvm_provide_object` menyuntikkan variabel sebagai teks JSON (membutuhkan `Control`), `lightvm_embedded` menjalankan bytecode yang dimuat dan mengembalikan `{ value, outputs, halted }` sebagai satu dokumen JSON (atau `NULL` saat run gagal), `lightvm_compile` menulis bytecode yang dimuat ke disk dan mengembalikan jalur keluaran, `lightvm_info` mengembalikan metadata versi, dan `lightvm_halt` meminta VM yang sedang berjalan berhenti (membutuhkan `Unsafe` plus `unsafe_mode`); kegagalan halt dilaporkan melalui `lightvm_last_error()`.

## Event Dan Callback
`lightvm_on` mendaftarkan fungsi C biasa plus slot `user_data`:

::: code-group

<<< @/examples/tpvmd/eventCallback.c{c:line-numbers}[Callback Event]

:::

Kontrak di sekitar callback:

*   Argumen pertama adalah nama event sebagai teks (`Start`, `Tick`, `Finish`, `Halt`, `Panic`), argumen kedua adalah *payload* sebagai teks JSON seperti `{"operation":"run"}` atau `null`.
*   Kedua pointer hanya valid selama panggilan berlangsung. Salin apa yang Anda butuhkan sebelum kembali.
*   Callback dipanggil sinkron pada *thread* yang menggerakkan VM, selama `lightvm_run` dan kerabatnya.
*   Perlakukan callback sebagai pengamat. Memanggil kembali ke handle yang sama secara reentran (menjalankan `lightvm_run` kedua di atasnya, misalnya) adalah perilaku tak terdefinisi; antrekan pekerjaannya dan tangani setelah panggilan kembali.
*   `user_data` bisa membawa apa pun, termasuk pointer ke konteks yang dialokasikan di *heap* yang Anda lepas saat VM dihancurkan.

## Memanggil Fungsi yang Diekspor
Ekspor menjembatani fungsi sisi VM ke host Anda. Ada dua gerbang: opcode `export` dibatasi ke mode nightly (selain itu penolakannya berupa `LVM007`), dan program harus benar-benar mengeksekusi instruksi `export`-nya sebelum panggilan bisa berhasil.

::: code-group

<<< @/examples/tpvmd/exportCall.c{c:line-numbers}[Panggilan Ekspor]

:::

`lightvm_export` hanya menyimpan nama ekspor: `lightvm_export_is_function` melaporkan 1 untuk fungsi dan 0 untuk variabel dengan menyelesaikan nama itu terhadap VM saat pemanggilan, sehingga ekspor yang dimuat setelah `lightvm_export` tetap terlihat, dan pemanggilan atau pembacaan sesungguhnya terjadi di `lightvm_export_call`. Argumen berupa array JSON atau `NULL` untuk tanpa argumen, dan hasilnya adalah teks JSON mentah. Handle terikat pada VM-nya: jangan pernah memanggilnya setelah `lightvm_free`-nya.

## Perkakas LTC
Fungsi *toolchain* mengubah antara bytecode JSON mentah dan perakitan LTC yang mudah dibaca. `lightvm_tools_stringify_ltc`, `lightvm_tools_parse_ltc`, dan `lightvm_tools_parse_ltc_array` bersifat tanpa-status dan tidak menerima handle. `lightvm_tools_optimize_bytecode` membangun ulang optimizer privat dari status perkakas VM sumber, sehingga VM sumber membutuhkan `Control`; masukannya bisa berupa array JSON itu sendiri atau string JSON yang mengandungnya. Keempatnya mengembalikan string yang dimiliki.
