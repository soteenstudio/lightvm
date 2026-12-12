# Siklus Eksekusi

## Memuat Dan Menjalankan
Load menerima bytecode sebagai teks array JSON, run mengeksekusinya dan mengembalikan hasil sebagai teks JSON, dan keduanya bisa dirantai. Program minimal:

::: code-group

<<< @/examples/tpvmd/minimalProgram.c{c:line-numbers}[Program Minimal]

:::

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:52b57d7d7c337bcf281a6a39521f32be31703a37c9c171c24f18e99b275f900e -->

Pointer options `NULL` berarti memakai nilai bawaan. Panggilan sekitar melengkapi siklusnya: `lightvm_provide` dan `lightvm_provide_object` menyuntikkan variabel sebagai teks JSON (membutuhkan `Control`), `lightvm_embedded` menjalankan bytecode yang dimuat dan mengembalikan `{ value, outputs, halted }` sebagai satu dokumen JSON (atau `NULL` saat run gagal), `lightvm_compile` menulis bytecode yang dimuat ke disk dan mengembalikan jalur keluaran, `lightvm_info` mengembalikan metadata versi, dan `lightvm_halt` meminta VM yang sedang berjalan berhenti (hanya membutuhkan kapabilitas `Unsafe`; `unsafe_mode` tidak diperlukan); kegagalan halt dilaporkan melalui `lightvm_last_error()`.

<!-- /coderabbit-ai-generated:v1 -->

## Event Dan Callback
`lightvm_on` mendaftarkan fungsi C biasa plus slot `user_data`:

::: code-group

<<< @/examples/tpvmd/eventCallback.c{c:line-numbers}[Callback Event]

:::

Kontrak di sekitar callback:

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:ea5054a195ab35c815e5bff110066e1d99e635e236b9f7f8caea8afd4987bce5 -->

*   Argumen pertama adalah nama event sebagai teks (`Start`, `Tick`, `Finish`, `Halt`, `Panic`), argumen kedua adalah *payload* sebagai teks JSON seperti `{"operation":"run"}` atau `null`.
*   Kedua pointer hanya valid selama panggilan berlangsung. Salin apa yang Anda butuhkan sebelum kembali.
*   Callback dipanggil sinkron pada *thread* yang menggerakkan VM, selama `lightvm_run` dan kerabatnya.
*   Perlakukan callback sebagai pengamat. Memanggil kembali ke handle yang sama secara reentran (menjalankan `lightvm_run` kedua di atasnya, misalnya) adalah perilaku tak terdefinisi; antrekan pekerjaannya dan tangani setelah panggilan kembali. Jangan panggil `lightvm_halt` dari dalam callback.
*   `user_data` bisa membawa apa pun, termasuk pointer ke konteks yang dialokasikan di *heap* yang Anda lepas saat VM dihancurkan.

<!-- /coderabbit-ai-generated:v1 -->

## Memanggil Fungsi yang Diekspor
<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:3672c469cb5d9e6faedfbe8cb965733abc8ee03af7ff59e8c424de8112a7b705 -->

Opcode `export` membutuhkan mode nightly; jika mode ini tidak aktif, pemuat menolaknya dengan `LVM007`. Saat program dimuat, fungsi yang diekspor langsung didaftarkan, sehingga dapat dipanggil tanpa menjalankan program atau mengeksekusi instruksi `export` terlebih dahulu.

<!-- /coderabbit-ai-generated:v1 -->

::: code-group

<<< @/examples/tpvmd/exportCall.c{c:line-numbers}[Panggilan Ekspor]

:::

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:496c5387ff91e07f141bcf8afd668e792e329ec2b46a30c090d69f1dec7a47a5 -->

`lightvm_export` hanya menyimpan nama ekspor: `lightvm_export_is_function` melaporkan 1 untuk fungsi dan 0 untuk variabel dengan menyelesaikan nama itu terhadap VM saat pemanggilan, sehingga ekspor yang dimuat setelah `lightvm_export` tetap terlihat, dan pemanggilan atau pembacaan sesungguhnya terjadi di `lightvm_export_call`. Argumen berupa array JSON atau `NULL` untuk tanpa argumen, dan hasilnya adalah teks JSON mentah. Handle terikat pada VM-nya: jangan pernah memanggilnya setelah `lightvm_free`-nya. Membaca variabel yang diekspor dapat memicu eksekusi program jika belum ada status runtime dari eksekusi sebelumnya.

<!-- /coderabbit-ai-generated:v1 -->

## Perkakas LTC
Fungsi *toolchain* mengubah antara bytecode JSON mentah dan perakitan LTC yang mudah dibaca. `lightvm_tools_stringify_ltc`, `lightvm_tools_parse_ltc`, dan `lightvm_tools_parse_ltc_array` bersifat tanpa-status dan tidak menerima handle. `lightvm_tools_optimize_bytecode` membangun ulang optimizer privat dari status perkakas VM sumber, sehingga VM sumber membutuhkan `Control`; masukannya bisa berupa array JSON itu sendiri atau string JSON yang mengandungnya. Keempatnya mengembalikan string yang dimiliki.
