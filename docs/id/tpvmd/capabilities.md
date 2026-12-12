# Kapabilitas Dan Bawaan
VM berbasis kapabilitas: setiap operasi istimewa memeriksa set kapabilitas yang diberikan saat konstruksi. Kapabilitas tidak bisa ditambahkan belakangan, sehingga pembungkus Anda sebaiknya mengeksposnya sebagai preset saat konstruksi.

| Kapabilitas | Mengatur |
| --- | --- |
| `Control` | Menyuntikkan variabel, menjalankan program (`lightvm_run`, `lightvm_embedded`), memanggil fungsi yang diekspor, mengompilasi bytecode, optimasi bytecode |
| `Observe` | `lightvm_inspect` |
| `Debug` | Membaca dan mengosongkan paniclog yang tersimpan |
| `Unsafe` | `lightvm_halt` |

`lightvm_config_default()` mengembalikan nilai bawaan yang sama dengan antarmuka TypeScript: kapabilitas bawaan hanya Observe, `max_io` 100, `max_import` 3, `max_alloc` 50, `max_call` 200, `max_jump` 100, `max_ticks` 1_000_000, `max_stack_size` 128, `hint` dan `diagnostic_links` aktif, `backtrace`, `explain`, dan `nightly` nonaktif, `allowed_imports` kosong, `unsafe_mode` nonaktif, dan *time budget* memakai bawaan VM. Salin struct-nya, ubah hanya field yang Anda butuhkan, lalu kirimkan ke `lightvm_new`.

::: info
Set kapabilitas sudah tetap pada saat `lightvm_new`; tidak ada panggilan belakangan yang bisa melebarkannya. Modelkan hal ini di konstruktor pembungkus Anda, bukan di sebuah *setter*.
:::
