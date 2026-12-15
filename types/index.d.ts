/**
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 */
import { Instructions } from './generated/Instructions.js';
import { VMConfig } from './generated/VMConfig.js';
import { CompileConfig } from './generated/CompileConfig.js';
import { loadNapi } from './utils/loadNapi.js';
import { isMusl } from './utils/isMusl.js';
import { VMSystemError as VMError } from './utils/vmerror.js';
export type Listener = (payload?: any) => void;
export interface VMResult {
    value: any;
    outputs: string[];
    halted: boolean;
}
export interface ExportedHandle {
    call: (...args: any[]) => any;
}
/**
 * Error thrown by LightVM methods. Its `status`, `code`, and `message` fields
 * mirror the `{ status, code, message }` object the native interface returns
 * on failure.
 */
export interface LightVMError extends Error {
    status: 'error';
    code: string;
}
export declare enum Capability {
    Control = 0,
    Observe = 1,
    Debug = 2,
    Unsafe = 3
}
export declare enum VMEvent {
    Tick = 0,
    Halt = 1,
    Panic = 2,
    Start = 3,
    Finish = 4
}
export declare enum TargetArch {
    AArch64 = 0
}
export declare enum FileType {
    Assembly = 0,
    Binary = 1
}
export declare enum TimeBudget {
    Cheap = 0,
    Normal = 1,
    Expensive = 2
}
export declare class LightVM {
    private native;
    private instance;
    private config;
    private static readonly DEFAULTS;
    constructor(config?: Partial<VMConfig> & {
        caps?: Capability[];
    });
    private wrap;
    /**
     * Copies the native `{ status, code, message }` structure onto the thrown
     * Error so both interfaces expose the same failure information.
     */
    private static decorateError;
    private parseSafe;
    private updateConfig;
    setMaxIo: (val: number) => this;
    setMaxImport: (val: number) => this;
    setMaxAlloc: (val: number) => this;
    setMaxCall: (val: number) => this;
    setMaxJump: (val: number) => this;
    setMaxTicks: (val: number) => this;
    setMaxStackSize: (val: number) => this;
    setAllowedImports: (val: string[]) => this;
    setTimeBudget: (val: number) => this;
    withUnsafeMode: (en: boolean) => this;
    withNightly: (en: boolean) => this;
    withBacktrace: (en: boolean) => this;
    withExplain: (en: boolean) => this;
    withHint: (en: boolean) => this;
    withDiagnosticLinks: (en: boolean) => this;
    info(): string;
    load(source: Instructions[] | string): this;
    run(options?: any): any;
    compile(config: CompileConfig): any;
    export(name: string): ExportedHandle;
    provide(nameOrObj: string | Record<string, any>, value?: any): this;
    halt(): void;
    on(event: VMEvent, fn: Listener): this;
    inspect(): any;
    paniclog(): any;
    clearPaniclog(): void;
    embedded(): VMResult;
    tools(): {
        blackBox: (value: any) => any;
        bench: (name: string) => {
            bytes: (val: number) => /*elided*/ any;
            samples: (val: number) => /*elided*/ any;
            targetTime: (val: number) => /*elided*/ any;
            run: (setup: () => any, fn: (state: any) => any) => any;
        };
        optimizeBytecode: (bytecode: any) => any;
        stringifyLTC: (json: Instructions[]) => any;
        parseLTC: (code: string) => any;
        parseLTCArray: (code: string) => any;
    };
}
export { Instructions, loadNapi, isMusl, VMError };
