/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

// Standalone LightVM runtime for AArch64 Linux binaries.
// Raw syscalls only (write=64, read=63, exit=93): no libc, no toolchain.
// The value slot layout matches libs/io.c: tag 0=int, 1=bool, 2=f64 bits,
// 3=obj pointer, 4=string pointer. Print output is plain text (no ANSI
// color) so compiled programs stay pipe-friendly.

.section .rodata
rt_c_nl:        .asciz "\n"
rt_c_minus:     .asciz "-"
rt_c_true:      .asciz "true"
rt_c_false:     .asciz "false"
rt_c_nan:       .asciz "nan"
rt_c_inf:       .asciz "inf"
rt_c_null:      .asciz "(null)"
rt_c_dot:       .asciz "."
rt_c_zero:      .asciz "0"
rt_c_hex:       .asciz "0x"
rt_c_obj_open:  .asciz "{ /* object ptr: "
rt_c_obj_close: .asciz " }"
rt_c_arr_open:  .asciz "[ /* array ptr: "
rt_c_arr_close: .asciz " ]"
rt_c_obj_empty: .asciz "{}"
rt_c_arr_empty: .asciz "[]"
rt_c_clear:     .asciz "\033[H\033[J"

.section .data
rt_buf:         .space 64
rt_inbuf:       .space 128

.text

// Program entry: run main and terminate with its return value.
.global _start
_start:
    bl main
    mov x8, #93
    svc #0

// write(1, x1, x2): single unbuffered syscall so output order is exact.
rt_write_out:
    mov x0, #1
    mov x8, #64
    svc #0
    ret

// rt_puts: write the NUL-terminated string at x1 to stdout.
// Clobbers x0, x2, x3, x8.
rt_puts:
    mov x2, #0
.Lrt_puts_scan:
    add x3, x1, x2
    ldrb w3, [x3]
    cbz x3, .Lrt_puts_send
    add x2, x2, #1
    b .Lrt_puts_scan
.Lrt_puts_send:
    cbz x2, .Lrt_puts_done
    mov x0, #1
    mov x8, #64
    svc #0
.Lrt_puts_done:
    ret

// rt_utoa: format unsigned x5 into rt_buf backwards.
// Returns start pointer in x11 and length in x12.
// Clobbers x5, x13, x15, x16, x17, x18.
rt_utoa:
    adr x13, rt_buf
    add x13, x13, #64
    mov x18, #0
    mov x15, #10
.Lrt_utoa_loop:
    udiv x16, x5, x15
    msub x17, x16, x15, x5
    add x17, x17, #48
    sub x13, x13, #1
    strb w17, [x13]
    add x18, x18, #1
    add x5, x16, #0
    cbz x5, .Lrt_utoa_done
    b .Lrt_utoa_loop
.Lrt_utoa_done:
    add x11, x13, #0
    add x12, x18, #0
    ret

// lightvm_print(x0 = value slot pointer). Mirrors io.c lightvm_print.
lightvm_print:
    sub sp, sp, #16
    str x30, [sp]
    cbz x0, .Lrt_print_ret
    ldr x1, [x0]
    ldr x4, [x0, #8]
    cmp x1, #1
    b.eq .Lrt_print_bool
    cmp x1, #2
    b.eq .Lrt_print_float
    cmp x1, #3
    b.eq .Lrt_print_obj
    cmp x1, #4
    b.eq .Lrt_print_str
    // Tag 0 (and any fallback): signed integer.
    lsr x6, x4, #63
    cbz x6, .Lrt_int_positive
    adr x1, rt_c_minus
    bl rt_puts
    neg x4, x4
.Lrt_int_positive:
    add x5, x4, #0
    bl rt_utoa
    mov x1, x11
    mov x2, x12
    bl rt_write_out
.Lrt_print_ret:
    b .Lrt_print_epilog

.Lrt_print_bool:
    cbz x4, .Lrt_bool_false
    adr x1, rt_c_true
    bl rt_puts
    b .Lrt_bool_done
.Lrt_bool_false:
    adr x1, rt_c_false
    bl rt_puts
.Lrt_bool_done:
    b .Lrt_print_epilog

.Lrt_print_str:
    cbz x4, .Lrt_str_null
    add x1, x4, #0
    bl rt_puts
    b .Lrt_str_done
.Lrt_str_null:
    adr x1, rt_c_null
    bl rt_puts
.Lrt_str_done:
    b .Lrt_print_epilog

.Lrt_print_obj:
    cbz x4, .Lrt_obj_empty
    adr x1, rt_c_obj_open
    bl rt_puts
    bl rt_putshex
    adr x1, rt_c_obj_close
    bl rt_puts
    b .Lrt_print_epilog
.Lrt_obj_empty:
    adr x1, rt_c_obj_empty
    bl rt_puts
    b .Lrt_print_epilog

// Float print: f64 bits in x4, formatted exactly like printf("%f")
// (six digits after the decimal point).
.Lrt_print_float:
    lsr x6, x4, #52
    lsl x7, x6, #53
    lsr x7, x7, #53
    mov x9, #2047
    cmp x7, x9
    b.eq .Lrt_float_special
    lsr x10, x4, #63
    lsl x11, x4, #1
    lsr x11, x11, #1
    cbz x10, .Lrt_float_unsigned
    adr x1, rt_c_minus
    bl rt_puts
.Lrt_float_unsigned:
    fmov d0, x11
    movz x12, #0
    movk x12, #33920, lsl #32
    movk x12, #16686, lsl #48
    fmov d2, x12
    fmul d0, d0, d2
    fcvtzu x5, d0
    movn x13, #0
    cmp x5, x13
    b.ne .Lrt_float_scaled
    // Saturated (|x| >= ~1.8e13): print the integer part only.
    fmov d0, x11
    fcvtzu x5, d0
    mov x14, #0
    b .Lrt_float_emit
.Lrt_float_scaled:
    movz x15, #16960
    movk x15, #15, lsl #16
    udiv x16, x5, x15
    msub x14, x16, x15, x5
    add x5, x16, #0
.Lrt_float_emit:
    bl rt_utoa
    mov x1, x11
    mov x2, x12
    bl rt_write_out
    adr x1, rt_c_dot
    bl rt_puts
    // Six fractional digits, zero padded, built backwards.
    adr x13, rt_buf
    add x13, x13, #60
    mov x15, #10
    mov x16, #6
.Lrt_frac_loop:
    udiv x17, x14, x15
    msub x18, x17, x15, x14
    // Digit is the remainder; the quotient feeds the next iteration.
    add x18, x18, #48
    sub x13, x13, #1
    strb w18, [x13]
    add x14, x17, #0
    subs x16, x16, #1
    b.ne .Lrt_frac_loop
    mov x1, x13
    mov x2, #6
    bl rt_write_out
    b .Lrt_print_epilog

.Lrt_float_special:
    lsr x6, x4, #63
    cbz x6, .Lrt_special_nosign
    adr x1, rt_c_minus
    bl rt_puts
.Lrt_special_nosign:
    lsl x6, x4, #12
    cbz x6, .Lrt_special_inf
    adr x1, rt_c_nan
    bl rt_puts
    b .Lrt_special_done
.Lrt_special_inf:
    adr x1, rt_c_inf
    bl rt_puts
.Lrt_special_done:
    b .Lrt_print_epilog

.Lrt_print_epilog:
    ldr x30, [sp]
    add sp, sp, #16
    ret

// rt_putshex: print x4 as "0x" plus minimal lowercase hex digits.
// Clobbers x0-x8, x11-x17.
rt_putshex:
    sub sp, sp, #16
    str x30, [sp]
    adr x1, rt_c_hex
    bl rt_puts
    cbz x4, .Lrt_hex_zero
    adr x11, rt_buf
    add x12, x11, #16
    mov x13, #16
    mov x14, #15
.Lrt_hex_fill:
    and x15, x4, x14
    add x16, x15, #48
    cmp x15, #10
    b.lo .Lrt_hex_store
    add x16, x15, #87
.Lrt_hex_store:
    sub x12, x12, #1
    strb w16, [x12]
    lsr x4, x4, #4
    subs x13, x13, #1
    b.ne .Lrt_hex_fill
    // x12 now points at the most significant digit; trim leading zeros.
    add x16, x12, #16
    add x3, x12, #0
.Lrt_hex_trim:
    add x17, x16, #-1
    cmp x3, x17
    b.hs .Lrt_hex_send
    ldrb w15, [x3]
    cmp x15, #48
    b.ne .Lrt_hex_send
    add x3, x3, #1
    b .Lrt_hex_trim
.Lrt_hex_send:
    sub x2, x16, x3
    mov x1, x3
    bl rt_write_out
    b .Lrt_putshex_epilog
.Lrt_hex_zero:
    adr x1, rt_c_zero
    bl rt_puts
.Lrt_putshex_epilog:
    ldr x30, [sp]
    add sp, sp, #16
    ret

lightvm_println:
    sub sp, sp, #16
    str x30, [sp]
    bl lightvm_print
    adr x1, rt_c_nl
    bl rt_puts
    ldr x30, [sp]
    add sp, sp, #16
    ret

lightvm_stdout:
    b lightvm_print

lightvm_stdoutln:
    b lightvm_println

// lightvm_inspect_obj(x0 = value pointer): mirrors io.c lightvm_inspect_obj
// (no color, pointer debug format).
lightvm_inspect_obj:
    sub sp, sp, #16
    str x30, [sp]
    cbz x0, .Lrt_insp_obj_null
    add x4, x0, #0
    adr x1, rt_c_obj_open
    bl rt_puts
    bl rt_putshex
    adr x1, rt_c_obj_close
    bl rt_puts
    b .Lrt_insp_epilog
.Lrt_insp_obj_null:
    adr x1, rt_c_obj_empty
    bl rt_puts
    b .Lrt_insp_epilog

// lightvm_inspect_arr(x0 = value pointer): mirrors io.c lightvm_inspect_arr.
lightvm_inspect_arr:
    sub sp, sp, #16
    str x30, [sp]
    cbz x0, .Lrt_insp_arr_null
    add x4, x0, #0
    adr x1, rt_c_arr_open
    bl rt_puts
    bl rt_putshex
    adr x1, rt_c_arr_close
    bl rt_puts
    b .Lrt_insp_epilog
.Lrt_insp_arr_null:
    adr x1, rt_c_arr_empty
    bl rt_puts
.Lrt_insp_epilog:
    ldr x30, [sp]
    add sp, sp, #16
    ret

lightvm_clear_screen:
    sub sp, sp, #16
    str x30, [sp]
    adr x1, rt_c_clear
    bl rt_puts
    ldr x30, [sp]
    add sp, sp, #16
    ret

// lightvm_stdin(x0 = pointer to the 8-byte value slot): read one line and
// store the parsed i64 (0 when unparsable), matching io.c scanf("%lld").
lightvm_stdin:
    sub sp, sp, #16
    str x0, [sp]
    adr x1, rt_inbuf
    mov x2, #128
    mov x0, #0
    mov x8, #63
    svc #0
    add x6, x0, #0
    // Reject failed reads (negative return) before parsing.
    lsr x9, x6, #63
    cbnz x9, .Lrt_stdin_zero
    mov x3, #0
.Lrt_stdin_skip:
    cmp x3, x6
    b.hs .Lrt_stdin_zero
    add x10, x1, x3
    ldrb w11, [x10]
    cmp x11, #32
    b.eq .Lrt_stdin_skip_inc
    cmp x11, #9
    b.eq .Lrt_stdin_skip_inc
    cmp x11, #10
    b.eq .Lrt_stdin_skip_inc
    cmp x11, #13
    b.eq .Lrt_stdin_skip_inc
    b .Lrt_stdin_sign
.Lrt_stdin_skip_inc:
    add x3, x3, #1
    b .Lrt_stdin_skip
.Lrt_stdin_sign:
    mov x12, #0
    cmp x11, #45
    b.ne .Lrt_stdin_plus
    mov x12, #1
    add x3, x3, #1
    b .Lrt_stdin_digits
.Lrt_stdin_plus:
    cmp x11, #43
    b.ne .Lrt_stdin_digits
    add x3, x3, #1
.Lrt_stdin_digits:
    mov x5, #0
.Lrt_stdin_digit_loop:
    cmp x3, x6
    b.hs .Lrt_stdin_apply_sign
    add x10, x1, x3
    ldrb w11, [x10]
    cmp x11, #48
    b.lo .Lrt_stdin_apply_sign
    cmp x11, #57
    b.hi .Lrt_stdin_apply_sign
    sub x11, x11, #48
    mov x13, #10
    madd x5, x5, x13, x11
    add x3, x3, #1
    b .Lrt_stdin_digit_loop
.Lrt_stdin_apply_sign:
    cbz x12, .Lrt_stdin_store
    neg x5, x5
.Lrt_stdin_store:
    ldr x14, [sp]
    str x5, [x14]
    add sp, sp, #16
    ret
.Lrt_stdin_zero:
    mov x5, #0
    b .Lrt_stdin_store
