# Metode On <Badge type="warning" text="Nightly" />
Metode `on` adalah inti berbasis peristiwa dari `LightVM`, yang memungkinkan Anda untuk terhubung ke peristiwa siklus hidup VM tertentu. Dengan mendaftarkan callback, Anda dapat bereaksi terhadap perubahan status internal dan tonggak eksekusi.

## Menggunakan TypeScript
Untuk **TypeScript**, metode `on` memungkinkan Anda untuk melampirkan pendengar peristiwa yang akan dieksekusi setiap kali peristiwa terdaftar dipicu. Ini ideal untuk pencatatan log, memantau perubahan status VM, atau memicu eksekusi.

::: code-group

<<< @/examples/methodFunctions/onEventTick.ts{ts:line-numbers}[On Event Tick]

<<< @/examples/methodFunctions/onEventHalt.ts{ts:line-numbers}[On Event Halt]

<<< @/examples/methodFunctions/onEventStart.ts{ts:line-numbers}[On Event Start]

<<< @/examples/methodFunctions/onEventFinish.ts{ts:line-numbers}[On Event Finish]

:::

::: info Pengiriman Sinkron
Dalam **TypeScript** dan **Rust**, listener berjalan secara sinkron selama panggilan pemicu (`run`, `compile`, atau `halt`) masih berlangsung, sehingga skrip sekali-jalan mencetak setiap peristiwa sebelum keluar. Exception yang dilempar oleh listener **TypeScript** merambat keluar dari panggilan yang memicunya jika operasinya berhasil; jika operasinya sendiri gagal, error operasi tersebut yang diterima pemanggil, sedangkan exception listener dicetak ke stderr.
:::

## Menggunakan Rust
Dalam **Rust**, metode `on` memungkinkan Anda untuk mendefinisikan penanganan peristiwa yang terintegrasi langsung dengan logika sistem Anda. Ini memungkinkan pemberitahuan sinkron yang kuat ketika VM memasuki keadaan tertentu,

::: code-group

<<< @/examples/methodFunctions/on_event_tick.rs{rust:line-numbers}[On Event Tick]

<<< @/examples/methodFunctions/on_event_halt.rs{rust:line-numbers}[On Event Halt]

<<< @/examples/methodFunctions/on_event_start.rs{rust:line-numbers}[On Event Start]

<<< @/examples/methodFunctions/on_event_finish.rs{rust:line-numbers}[On Event Finish]

:::

::: info
**Kapabilitas yang Dibutuhkan**: tidak ada kapabilitas khusus

**Event yang Dimiliki**: `Tick`, `Halt`, `Panic`, `Start`, dan `Finish`
:::
