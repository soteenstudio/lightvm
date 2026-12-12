# Kontrak ABI
Halaman ini mendokumentasikan jaminan struktural yang bisa diandalkan pembungkus Anda. Setiap aturan di bawah ini ditegakkan oleh titik masuk C di `include/lightvm.h`.

## Handle Opaque
`LightVM` dan `LightVMExport` adalah struct C *opaque*. Anda tidak pernah mendereferensikannya, tidak pernah mengalokasikannya sendiri, dan tidak pernah menyalin byte-nya. Anda hanya meneruskan pointer yang diterima dari `lightvm_new` atau `lightvm_export` kembali ke API. Setiap fungsi yang menerima handle menoleransi `NULL`: sebuah handle null mengembalikan `NULL` (atau `LIGHTVM_ERR`) tanpa *crash* dan tanpa menimpa error yang menyebabkannya menjadi null.

## Struct Dan Nilai Enum
Konfigurasi mengalir melalui struct `#[repr(C)]` yang Anda isi dan kirimkan sebagai pointer; hasil kembali sebagai pointer ke string yang dimiliki atau sebagai nilai struct. Id enum adalah bilangan bulat tetap yang dibagikan dengan antarmuka TypeScript dan tidak boleh diberi nomor ulang oleh pembungkus Anda:

| Grup | Id |
| --- | --- |
| Kapabilitas | `LIGHTVM_CAPABILITY_CONTROL` = 0, `LIGHTVM_CAPABILITY_OBSERVE` = 1, `LIGHTVM_CAPABILITY_DEBUG` = 2, `LIGHTVM_CAPABILITY_UNSAFE` = 3 |
| Event | `LIGHTVM_EVENT_TICK` = 0, `LIGHTVM_EVENT_HALT` = 1, `LIGHTVM_EVENT_PANIC` = 2, `LIGHTVM_EVENT_START` = 3, `LIGHTVM_EVENT_FINISH` = 4 |
| *Time budget* | `LIGHTVM_TIME_BUDGET_DEFAULT` = -1, `LIGHTVM_TIME_BUDGET_CHEAP` = 0, `LIGHTVM_TIME_BUDGET_NORMAL` = 1, `LIGHTVM_TIME_BUDGET_EXPENSIVE` = 2 |
| Arsitektur target | `LIGHTVM_TARGET_ARCH_AARCH64` = 0 |
| Jenis berkas | `LIGHTVM_FILE_TYPE_ASSEMBLY` = 0, `LIGHTVM_FILE_TYPE_BINARY` = 1 |
| Status | `LIGHTVM_OK` = 0, `LIGHTVM_ERR` = -1 |

## Aturan Kepemilikan Memori
Kesalahan pada bagian ini membuat Anda bocor atau *double-free*. Aturan lengkapnya:

| Pointer | Pemilik dan masa hidup |
| --- | --- |
| `char *` dari `lightvm_run`, `lightvm_inspect`, `lightvm_embedded`, `lightvm_paniclog`, `lightvm_compile`, `lightvm_info`, `lightvm_export_call`, dan setiap hasil string `lightvm_tools_*` | Milik Anda. Lepaskan dengan `lightvm_string_free`. |
| `const char *` dari `lightvm_last_error` | Dipinjam dari slot *thread-local*. Jangan lepaskan. Tetap valid sampai panggilan gagal berikutnya pada *thread* yang sama. |
| `LightVM *` dari `lightvm_new` | Milik Anda. Lepaskan dengan `lightvm_free`, yang menerima `NULL`. |
| `LightVMExport *` dari `lightvm_export` | Milik Anda. Lepaskan dengan `lightvm_export_free` **sebelum** `lightvm_free` pemiliknya. |
| Array di dalam `LightVMConfig` (`caps`, `allowed_imports`) | Dipinjam hanya selama panggilan `lightvm_new`; VM menyalinnya selama panggilan berlangsung. |
| `caps` yang dikembalikan `lightvm_config_default` | Menunjuk ke penyimpanan statis yang hidup selama proses berjalan. |

## Rantai Handle
*Setter* dan pemutar balik mengembalikan handle yang sama sehingga panggilan bersarang seperti `return this` pada API TypeScript. Saat gagal mereka mengembalikan `NULL`, dan handle `NULL` tetap `NULL` melalui panggilan berantai apa pun tanpa menimpa error sebelumnya.

::: code-group

<<< @/examples/tpvmd/handleChaining.c{c:line-numbers}[Rantai Handle]

:::
