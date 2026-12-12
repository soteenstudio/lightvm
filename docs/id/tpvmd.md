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
Halaman ini ditulis untuk para pakar. Anda diharapkan sudah mengenal mekanisme FFI bahasa target Anda (deklarasi FFI, konvensi pemasangan, pemuatan simbol), cara representasi JSON di runtime Anda, serta model *threading*-nya. Anda tidak perlu mengenal Rust: header sudah berdiri sendiri dan setiap detail semantik yang Anda andalkan dijelaskan di sini.

Jika Anda hanya perlu memanggil LightVM dari Node.js atau langsung dari Rust, gunakan binding resmi. TPVMD adalah jalur yang lebih berat dan hanya ada untuk bahasa yang belum didukung.

## Membangun Distribusi

### Artefak Dan Header
Bangun dari *checkout* yang bersih agar header dan binari berasal dari *commit* yang sama:

```sh
git clone https://github.com/soteenstudio/lightvm.git
cd lightvm
cargo build --release --locked
```

Pustaka berada di `target/release/` sebagai `lightvm.dll` di Windows, `liblightvm.so` di Linux, dan `liblightvm.dylib` di macOS. Salin pustaka itu bersama `include/lightvm.h` ke dalam artefak distribusi Anda. Crate dikompilasi dengan `crate-type = ["rlib", "cdylib"]`, sehingga build yang sama juga menghasilkan pustaka Rust.

Kirimkan header dan binari dari versi yang sama. ABI tidak memiliki ruang nama dan simbol tidak diberi versi: pembungkus yang dibangun terhadap satu header harus memuat pustaka dari rilis yang persis sama. Saat memuat, periksa simbol probe seperti `lightvm_config_default` dengan `GetProcAddress` atau `dlsym` dan langsung gagal bila simbol itu tidak ada.

### Gerbang Fitur
ABI C hanya dikompilasi ketika dua kondisi terpenuhi: fitur `node` tidak aktif dan target build bukan `wasm32`. Build npm resmi mengaktifkan `node` dan karena itu menghapus simbol C sepenuhnya, sementara target wasm menggantinya dengan permukaan `wasm-bindgen`. Untuk TPVMD, Anda selalu membangun dari set fitur default secara *source build*; tidak ada binari pihak ketiga yang siap diunduh.

## Kontrak ABI

### Handle Opaque
`LightVM` dan `LightVMExport` adalah struct C *opaque*. Anda tidak pernah mendereferensikannya, tidak pernah mengalokasikannya sendiri, dan tidak pernah menyalin byte-nya. Anda hanya meneruskan pointer yang diterima dari `lightvm_new` atau `lightvm_export` kembali ke API. Setiap fungsi yang menerima handle menoleransi `NULL`: sebuah handle null mengembalikan `NULL` (atau `LIGHTVM_ERR`) tanpa *crash* dan tanpa menimpa error yang menyebabkannya menjadi null.

### Struct Dan Nilai Enum
Konfigurasi mengalir melalui struct `#[repr(C)]` yang Anda isi dan kirimkan sebagai pointer; hasil kembali sebagai pointer ke string yang dimiliki atau sebagai nilai struct. Id enum adalah bilangan bulat tetap yang dibagikan dengan antarmuka TypeScript dan tidak boleh diberi nomor ulang oleh pembungkus Anda:

| Grup | Id |
| --- | --- |
| Kapabilitas | `LIGHTVM_CAPABILITY_CONTROL` = 0, `LIGHTVM_CAPABILITY_OBSERVE` = 1, `LIGHTVM_CAPABILITY_DEBUG` = 2, `LIGHTVM_CAPABILITY_UNSAFE` = 3 |
| Event | `LIGHTVM_EVENT_TICK` = 0, `LIGHTVM_EVENT_HALT` = 1, `LIGHTVM_EVENT_PANIC` = 2, `LIGHTVM_EVENT_START` = 3, `LIGHTVM_EVENT_FINISH` = 4 |
| *Time budget* | `LIGHTVM_TIME_BUDGET_DEFAULT` = -1, `LIGHTVM_TIME_BUDGET_CHEAP` = 0, `LIGHTVM_TIME_BUDGET_NORMAL` = 1, `LIGHTVM_TIME_BUDGET_EXPENSIVE` = 2 |
| Arsitektur target | `LIGHTVM_TARGET_ARCH_AARCH64` = 0 |
| Jenis berkas | `LIGHTVM_FILE_TYPE_ASSEMBLY` = 0, `LIGHTVM_FILE_TYPE_BINARY` = 1 |
| Status | `LIGHTVM_OK` = 0, `LIGHTVM_ERR` = -1 |

### Aturan Kepemilikan Memori
Kesalahan pada bagian ini membuat Anda bocor atau *double-free*. Aturan lengkapnya:

| Pointer | Pemilik dan masa hidup |
| --- | --- |
| `char *` dari `lightvm_run`, `lightvm_inspect`, `lightvm_embedded`, `lightvm_paniclog`, `lightvm_compile`, `lightvm_info`, `lightvm_export_call`, dan setiap hasil string `lightvm_tools_*` | Milik Anda. Lepaskan dengan `lightvm_string_free`. |
| `const char *` dari `lightvm_last_error` | Dipinjam dari slot *thread-local*. Jangan lepaskan. Tetap valid sampai panggilan gagal berikutnya pada *thread* yang sama. |
| `LightVM *` dari `lightvm_new` | Milik Anda. Lepaskan dengan `lightvm_free`, yang menerima `NULL`. |
| `LightVMExport *` dari `lightvm_export` | Milik Anda. Lepaskan dengan `lightvm_export_free` **sebelum** `lightvm_free` pemiliknya. |
| Array di dalam `LightVMConfig` (`caps`, `allowed_imports`) | Dipinjam hanya selama panggilan `lightvm_new`; VM menyalinnya selama panggilan berlangsung. |
| `caps` yang dikembalikan `lightvm_config_default` | Menunjuk ke penyimpanan statis yang hidup selama proses berjalan. |

## Penanganan Error
API menandai kegagalan dengan `NULL` atau `LIGHTVM_ERR` dan menjelaskannya lewat `lightvm_last_error()`, yang mengembalikan pesan panggilan gagal terakhir **pada *thread* pemanggil**. Slot ini bersifat *thread-local*, jadi selalu baca pada *thread* yang melakukan panggilan. Pesan juga dicerminkan ke stderr, yang nyaman saat tahap awal dan bisa dibungkam oleh pembungkus Anda.

Tiga hal berikut penting bagi penulis binding:

*   **Penahanan panic.** Setiap titik masuk menjalankan badan Anda di dalam penjaga panic. Panic Rust tidak pernah mengurai melewati batas FFI ke bahasa Anda; panic ditangkap dan dikonversi menjadi pengembalian `NULL` dengan pesan `Panic caught at the C ABI boundary`.
*   **Kode error.** Pesan membawa identifikator stabil seperti `LVM007` yang bisa Anda cocokkan tanpa mengurai teks. Lihat referensi kode error, misalnya [LVM007](/id/api-reference/error-codes/lvm007-code).
*   **Integritas rantai.** Ketika panggilan berantai gagal, `lightvm_last_error()` mempertahankan pesan kegagalan aslinya; `NULL` yang berlanjut melalui panggilan berantai selanjutnya tidak menimpanya.

Idiom pembungkusnya seperti ini: periksa nilai kembalian, ambil `lightvm_last_error()`, salin pesan ke string native yang baru dialokasikan, lalu lemparkan *exception* atau nilai error native bahasa Anda darinya. Jangan pernah biarkan pointer error yang dipinjam itu lolos dari pembungkus Anda.

## Kapabilitas Dan Bawaan
VM berbasis kapabilitas: setiap operasi istimewa memeriksa set kapabilitas yang diberikan saat konstruksi. Kapabilitas tidak bisa ditambahkan belakangan, sehingga pembungkus Anda sebaiknya mengeksposnya sebagai preset saat konstruksi.

| Kapabilitas | Mengatur |
| --- | --- |
| `Control` | Menyuntikkan variabel, memanggil fungsi yang diekspor, optimasi bytecode |
| `Observe` | `lightvm_inspect` |
| `Debug` | Membaca dan mengosongkan paniclog yang tersimpan |
| `Unsafe` | `lightvm_halt` |

`lightvm_config_default()` mengembalikan nilai bawaan yang sama dengan antarmuka TypeScript: kapabilitas bawaan hanya Observe, `max_io` 100, `max_import` 3, `max_alloc` 50, `max_call` 200, `max_jump` 100, `max_ticks` 1_000_000, `max_stack_size` 128, `hint` dan `diagnostic_links` aktif, `backtrace`, `explain`, dan `nightly` nonaktif, `allowed_imports` kosong, `unsafe_mode` nonaktif, dan *time budget* memakai bawaan VM. Salin struct-nya, ubah hanya field yang Anda butuhkan, lalu kirimkan ke `lightvm_new`.

## Rantai Handle
*Setter* dan pemutar balik mengembalikan handle yang sama sehingga panggilan bersarang seperti `return this` pada API TypeScript. Saat gagal mereka mengembalikan `NULL`, dan handle `NULL` tetap `NULL` melalui panggilan berantai apa pun tanpa menimpa error sebelumnya.

```c
LightVM *vm = lightvm_new(NULL); /* NULL uses lightvm_config_default() */
if (vm == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  return 1;
}
/* Setters return the same handle, or NULL when the value is rejected. */
if (lightvm_set_max_ticks(vm, 1000) == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
lightvm_with_nightly(vm, true);
lightvm_free(vm);
```

## Siklus Eksekusi

### Memuat Dan Menjalankan
Load menerima bytecode sebagai teks array JSON, run mengeksekusinya dan mengembalikan hasil sebagai teks JSON, dan keduanya bisa dirantai. Program minimal:

```c
LightVM *vm = lightvm_new(NULL);
if (lightvm_load(vm, "[[\"push\",42],[\"stop\"]]") == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
LightVMRunOptions options = { .capture_return = true };
char *result = lightvm_run(vm, &options);
if (result != NULL) {
  printf("%s\n", result); /* JSON, includes 42 */
  lightvm_string_free(result);
}
char *state = lightvm_inspect(vm);
lightvm_string_free(state);
lightvm_free(vm);
```

Pointer options `NULL` berarti memakai nilai bawaan. Panggilan sekitar melengkapi siklusnya: `lightvm_provide` dan `lightvm_provide_object` menyuntikkan variabel sebagai teks JSON (membutuhkan `Control`), `lightvm_embedded` menjalankan bytecode yang dimuat dan mengembalikan `{ value, outputs, halted }` sebagai satu dokumen JSON, `lightvm_compile` menulis bytecode yang dimuat ke disk dan mengembalikan jalur keluaran, `lightvm_info` mengembalikan metadata versi, dan `lightvm_halt` memaksa VM yang sedang berjalan berhenti (membutuhkan `Unsafe`).

### Event Dan Callback
`lightvm_on` mendaftarkan fungsi C biasa plus slot `user_data`:

```c
static void on_event(const char *event, const char *payload, void *user_data) {
  printf("%s %s\n", event, payload);
}

lightvm_on(vm, LIGHTVM_EVENT_START, on_event, NULL);
```

Kontrak di sekitar callback:

*   Argumen pertama adalah nama event sebagai teks (`Start`, `Tick`, `Finish`, `Halt`, `Panic`), argumen kedua adalah *payload* sebagai teks JSON seperti `{"operation":"run"}` atau `null`.
*   Kedua pointer hanya valid selama panggilan berlangsung. Salin apa yang Anda butuhkan sebelum kembali.
*   Callback dipanggil sinkron pada *thread* yang menggerakkan VM, selama `lightvm_run` dan kerabatnya.
*   Perlakukan callback sebagai pengamat. Memanggil kembali ke handle yang sama secara reentran (menjalankan `lightvm_run` kedua di atasnya, misalnya) adalah perilaku tak terdefinisi; antrekan pekerjaannya dan tangani setelah panggilan kembali.
*   `user_data` bisa membawa apa pun, termasuk pointer ke konteks yang dialokasikan di *heap* yang Anda lepas saat VM dihancurkan.

### Memanggil Fungsi yang Diekspor
Ekspor menjembatani fungsi sisi VM ke host Anda. Ada dua gerbang: opcode `export` dibatasi ke mode nightly (selain itu penolakannya berupa `LVM007`), dan program harus benar-benar mengeksekusi instruksi `export`-nya sebelum panggilan bisa berhasil.

```c
LightVM *vm = lightvm_new(NULL);
lightvm_with_nightly(vm, true);
lightvm_load(vm, source); /* source contains ["export","add"] */
lightvm_run(vm, NULL);    /* executes the export opcode */

LightVMExport *add = lightvm_export(vm, "add");
char *out = lightvm_export_call(vm, add, "[5, 6]"); /* Control required */
printf("%s\n", out); /* the raw JSON result, 11 */
lightvm_string_free(out);
lightvm_export_free(add);  /* before lightvm_free */
lightvm_free(vm);
```

`lightvm_export` hanya membangun handle dan memvalidasi secara tertunda: `lightvm_export_is_function` melaporkan 1 untuk fungsi dan 0 untuk variabel, sementara pencarian sesungguhnya terjadi di `lightvm_export_call`. Argumen berupa array JSON atau `NULL` untuk tanpa argumen, dan hasilnya adalah teks JSON mentah. Handle terikat pada VM-nya: jangan pernah memanggilnya setelah `lightvm_free`-nya.

## Perkakas LTC
Fungsi *toolchain* mengubah antara bytecode JSON mentah dan perakitan LTC yang mudah dibaca. `lightvm_tools_stringify_ltc`, `lightvm_tools_parse_ltc`, dan `lightvm_tools_parse_ltc_array` bersifat tanpa-status dan tidak menerima handle. `lightvm_tools_optimize_bytecode` membangun ulang optimizer privat dari status perkakas VM sumber, sehingga VM sumber membutuhkan `Control`; masukannya bisa berupa array JSON itu sendiri atau string JSON yang mengandungnya. Keempatnya mengembalikan string yang dimiliki.

## Model Threading
Slot error bersifat *thread-local*, satu-satunya jaminan lintas-*thread* yang diberikan ABI. Pustaka tidak menyerialisasi akses ke handle untuk Anda. Sebagai penulis distribusi, adopsi aturan berikut dan dokumentasikan di pembungkus Anda:

*   Berikan setiap `LightVM *` satu *thread* pemilik tunggal. Jika Anda harus membagikannya, bungkus setiap panggilan dalam disiplin penguncian eksternal bahasa Anda.
*   Baca `lightvm_last_error()` pada *thread* yang gagal, segera setelah panggilan gagal, sebelum panggilan API lain pada *thread* itu.
*   Callback berjalan pada *thread* VM; `user_data` adalah tanggung jawab Anda untuk membuatnya aman di batas tersebut.
*   Jangan lepaskan handle dari *thread* berbeda selagi *thread* lain mungkin masih mengeksekusi di dalamnya.

## Resep Porting
Port yang berfungsi mengikuti urutan yang sama terlepas dari bahasa target:

1.  Bangun pustaka dari sumber dengan `cargo build --release --locked` dan kemas bersama `include/lightvm.h`.
2.  Hasilkan binding dari header dengan generator ekosistem Anda (bindgen dan c2ffi adalah pilihan umum), atau tulis blok `extern` dengan tangan; header cukup kecil untuk ditranskripsi dengan setia.
3.  Bungkus `LightVM *` dalam tipe handle native yang destrukturnya memanggil `lightvm_free`, dan lakukan hal yang sama untuk `LightVMExport *` dengan `lightvm_export_free` yang didaftarkan sebelum pemutusan VM.
4.  Petakan setiap pengembalian `NULL` atau `LIGHTVM_ERR` ke error native yang dilemparkan dari `lightvm_last_error()`, menyalin pesan keluar dari buffer yang dipinjam.
5.  Jembatani JSON dengan pustaka JSON bahasa Anda di kedua arah; jangan pernah merakit atau mengurai *payload* VM dengan penggabungan string.
6.  Ekspos preset kapabilitas saat konstruksi, karena set kapabilitas tidak bisa dilebarkan setelah `lightvm_new`.
7.  Sediakan API registrasi event yang mengemas *closure* di balik fungsi C plus `user_data`, dan dokumentasikan aturan tanpa-reentran.
8.  Jalankan suite konformansi terhadap header: handle null, nilai yang ditolak, JSON buruk, kapabilitas yang hilang, *setter* berantai, pengiriman event, panggilan ekspor dengan dan tanpa mode nightly, serta penahanan panic.
9.  Periksa keberadaan simbol saat memuat dan sematkan pembungkus ke versi pustaka persis yang digunakannya untuk membangun.

Pembungkus Python minimal dengan `ctypes` menunjukkan bentuk yang dituju setiap port:

```python
import ctypes

lib = ctypes.CDLL("./liblightvm.so")
lib.lightvm_new.restype = ctypes.c_void_p
lib.lightvm_last_error.restype = ctypes.c_char_p
lib.lightvm_load.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
lib.lightvm_run.restype = ctypes.c_void_p
lib.lightvm_string_free.argtypes = [ctypes.c_void_p]
lib.lightvm_free.argtypes = [ctypes.c_void_p]

def check(ptr):
    if not ptr:
        raise RuntimeError(lib.lightvm_last_error().decode())
    return ptr

vm = check(lib.lightvm_new(None))
check(lib.lightvm_load(vm, b'[["push",42],["stop"]]'))
raw = check(lib.lightvm_run(vm, None))
try:
    print(ctypes.string_at(raw).decode())
finally:
    lib.lightvm_string_free(raw)
lib.lightvm_free(vm)
```

## Referensi Simbol
Permukaan ekspor lengkap, dikelompokkan seperti di `include/lightvm.h`. Tanda tangan disalin verbatim dari header; jadikan header itu sendiri sebagai otoritas.

```c
/* Errors and memory */
const char *lightvm_last_error(void);
void lightvm_string_free(char *text);

/* Lifecycle */
LightVMConfig lightvm_config_default(void);
LightVM *lightvm_new(const LightVMConfig *config);
void lightvm_free(LightVM *vm);

/* Chainable setters: return the same handle, or NULL on error */
LightVM *lightvm_set_max_io(LightVM *vm, size_t value);
LightVM *lightvm_set_max_import(LightVM *vm, size_t value);
LightVM *lightvm_set_max_alloc(LightVM *vm, size_t value);
LightVM *lightvm_set_max_call(LightVM *vm, size_t value);
LightVM *lightvm_set_max_jump(LightVM *vm, size_t value);
LightVM *lightvm_set_max_ticks(LightVM *vm, uint64_t value);
LightVM *lightvm_set_max_stack_size(LightVM *vm, size_t value);
LightVM *lightvm_set_allowed_imports(LightVM *vm, const char *json_array);
LightVM *lightvm_set_time_budget(LightVM *vm, int budget);
LightVM *lightvm_with_unsafe_mode(LightVM *vm, bool enabled);
LightVM *lightvm_with_nightly(LightVM *vm, bool enabled);
LightVM *lightvm_with_backtrace(LightVM *vm, bool enabled);
LightVM *lightvm_with_explain(LightVM *vm, bool enabled);
LightVM *lightvm_with_hint(LightVM *vm, bool enabled);
LightVM *lightvm_with_diagnostic_links(LightVM *vm, bool enabled);

/* Execution */
LightVM *lightvm_load(LightVM *vm, const char *source);
LightVM *lightvm_provide(LightVM *vm, const char *name, const char *value_json);
LightVM *lightvm_provide_object(LightVM *vm, const char *json_object);
LightVM *lightvm_on(LightVM *vm, int event, lightvm_event_cb callback, void *user_data);
char *lightvm_run(LightVM *vm, const LightVMRunOptions *options);
char *lightvm_inspect(LightVM *vm);
char *lightvm_embedded(LightVM *vm);
char *lightvm_paniclog(LightVM *vm);
int lightvm_clear_paniclog(LightVM *vm);
void lightvm_halt(LightVM *vm);
char *lightvm_info(LightVM *vm); /* unavailable with the wasm feature */
LightVMCompileConfig lightvm_compile_config_default(void);
char *lightvm_compile(LightVM *vm, const LightVMCompileConfig *config);

/* Exports */
LightVMExport *lightvm_export(LightVM *vm, const char *name);
int lightvm_export_is_function(const LightVMExport *handle);
char *lightvm_export_call(LightVM *vm, const LightVMExport *handle, const char *args_json);
void lightvm_export_free(LightVMExport *handle);

/* LTC tools */
char *lightvm_tools_optimize_bytecode(LightVM *vm, const char *input);
char *lightvm_tools_stringify_ltc(const char *input);
char *lightvm_tools_parse_ltc(const char *code);
char *lightvm_tools_parse_ltc_array(const char *code);
```

::: info Tingkat Dukungan
ABI C adalah fitur **Preview**: simbol-simbol di atas cukup stabil untuk dibangun di atasnya, tetapi permukaannya masih bisa disempurnakan sebelum mencapai tingkat [Stable](/id/support-levels). Lapangkan kekurangannya di pelacak isu dan kunci pembungkus Anda ke versi pustaka.
:::
