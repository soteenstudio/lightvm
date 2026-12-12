# Distribusi VM Pihak Ketiga (TPVMD) <Badge type="warning" text="Preview" />
Sebuah **Distribusi VM Pihak Ketiga (TPVMD)** membundel LightVM di dalam bahasa atau runtime yang tidak memiliki binding resmi, dengan menyasar ABI C yang stabil alih-alih API Rust atau TypeScript.

## Apa Itu TPVMD
LightVM dikirim dengan integrasi resmi untuk Rust, TypeScript, dan WebAssembly. TPVMD mencakup semuanya yang lain: Go, Python, Zig, Java, C#, Ruby, Swift, Lua, target *embedded*, atau runtime internal apa pun yang ingin Anda sisipkan VM-nya. Alih-alih menunggu binding resmi, Anda membangun dan memelihara distribusi Anda sendiri.

Sebuah distribusi terdiri dari tiga bagian:

*   Pustaka C hasil kompilasi (`lightvm.dll`, `liblightvm.so`, atau `liblightvm.dylib`) yang dihasilkan oleh build Rust.
*   Header C, `include/lightvm.h`, yang merupakan kontrak normatif tunggal dari ABI.
*   Pembungkus bahasa Anda: binding hasil generator, tipe handle RAII, pemetaan error, dan jembatan JSON.

Semuanya yang melewati batas berupa ABI C ditambah teks isi JSON. Inti VM, eksekusi bytecode, dan sistem kapabilitas tetap berada di dalam inti Rust dan tidak pernah bocor ke pembungkus Anda.

## Audiens Dan Asumsi
Panduan ini ditulis untuk para pakar. Anda diharapkan sudah mengenal mekanisme FFI bahasa target Anda (deklarasi FFI, konvensi pemasangan, pemuatan simbol), cara representasi JSON di runtime Anda, serta model *threading*-nya. Anda tidak perlu mengenal Rust: header sudah berdiri sendiri dan setiap detail semantik yang Anda andalkan dijelaskan di sini.

Jika Anda hanya perlu memanggil LightVM dari Node.js atau langsung dari Rust, gunakan binding resmi. TPVMD adalah jalur yang lebih berat dan hanya ada untuk bahasa yang belum didukung.

## Isi Panduan

*   [Membangun Distribusi](/id/tpvmd/building)
*   [Kontrak ABI](/id/tpvmd/abi-contract)
*   [Penanganan Error](/id/tpvmd/error-handling)
*   [Kapabilitas Dan Bawaan](/id/tpvmd/capabilities)
*   [Siklus Eksekusi](/id/tpvmd/execution)
*   [Model Threading](/id/tpvmd/threading)
*   [Resep Porting](/id/tpvmd/porting)
*   [Referensi Simbol](/id/tpvmd/symbol-reference)
