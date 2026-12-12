# Membangun Distribusi

## Artefak Dan Header
Bangun dari *checkout* yang bersih agar header dan binari berasal dari *commit* yang sama:

::: code-group

<<< @/examples/tpvmd/build.sh{sh:line-numbers}[Build]

:::

Pustaka berada di `target/release/` sebagai `lightvm.dll` di Windows, `liblightvm.so` di Linux, dan `liblightvm.dylib` di macOS. Salin pustaka itu bersama `include/lightvm.h` ke dalam artefak distribusi Anda. Crate dikompilasi dengan `crate-type = ["rlib", "cdylib"]`, sehingga build yang sama juga menghasilkan pustaka Rust.

Kirimkan header dan binari dari versi yang sama. ABI tidak memiliki ruang nama dan simbol tidak diberi versi: pembungkus yang dibangun terhadap satu header harus memuat pustaka dari rilis yang persis sama. Saat memuat, periksa simbol probe seperti `lightvm_config_default` dengan `GetProcAddress` atau `dlsym` dan langsung gagal bila simbol itu tidak ada.

## Gerbang Fitur
ABI C hanya dikompilasi ketika dua kondisi terpenuhi: fitur `node` tidak aktif dan target build bukan `wasm32`. Build npm resmi mengaktifkan `node` dan karena itu menghapus simbol C sepenuhnya, sementara target wasm menggantinya dengan permukaan `wasm-bindgen`. Untuk TPVMD, Anda selalu membangun dari set fitur default secara *source build*; tidak ada binari pihak ketiga yang siap diunduh.
