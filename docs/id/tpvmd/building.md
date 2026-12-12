# Membangun Distribusi

## Artefak Dan Header
Setiap rilis GitHub mengirimkan arsip TPVMD yang sudah jadi. Buka tab [Releases](https://github.com/soteenstudio/lightvm/releases) pada repositori ini, pilih arsip untuk platform Anda, lalu ekstrak:

::: code-group

<<< @/examples/tpvmd/download.sh{sh:line-numbers}[Unduh]

:::

Setiap arsip memasangkan pustaka bersama `include/lightvm.h` dari commit yang sama: `lightvm.dll` di Windows, `liblightvm.so` di Linux dan `liblightvm.dylib` di macOS. Crate dikompilasi dengan `crate-type = ["rlib", "cdylib"]`, sehingga build yang sama juga menghasilkan pustaka Rust.

Kirimkan header dan binari dari versi yang sama. ABI tidak memiliki ruang nama dan simbol tidak diberi versi: pembungkus yang dibangun terhadap satu header harus memuat pustaka dari rilis yang persis sama. Saat memuat, periksa simbol probe seperti `lightvm_config_default` dengan `GetProcAddress` atau `dlsym` dan langsung gagal bila simbol itu tidak ada.

## Gerbang Fitur
ABI C hanya dikompilasi ketika dua kondisi terpenuhi: fitur `node` tidak aktif dan target build bukan `wasm32`. Build npm resmi mengaktifkan `node` dan karena itu menghapus simbol C sepenuhnya, sementara target wasm menggantinya dengan permukaan `wasm-bindgen`. Arsip yang dilampirkan dibangun dengan set fitur default, jadi setiap artefak TPVMD pra-kompilasi berisi simbol C; jika platform Anda tidak ada di rilis, bangun set fitur default dari sumber dengan `cargo build --profile tpvmd --locked`, profil unwind yang sama dengan arsip yang dilampirkan.
