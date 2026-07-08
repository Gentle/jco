import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { assert, suite, test } from 'vitest';

import { transpileBytes } from '../src/transpile.js';
import { parse } from '../src/wasm-tools.js';
import { readComponentBytes, setupAsyncTest } from './helpers.js';

const COMPONENT_PATH = fileURLToPath(
    new URL('./fixtures/components/runtime/imported-core-module.component.wat', import.meta.url),
);
const CORE_MODULE_PATH = fileURLToPath(new URL('./fixtures/runtime/imported-core-module.core.wat', import.meta.url));
const CALLBACK_COMPONENT_PATH = fileURLToPath(
    new URL('./fixtures/components/p3/imported-core-callback.wat', import.meta.url),
);
const SHIM_CALLBACK_COMPONENT_PATH = fileURLToPath(
    new URL('./fixtures/components/p3/imported-shim-lowered-callback.wat', import.meta.url),
);

/** Name under which the component imports its core module */
const CORE_IMPORT_NAME = 'adder-core';

// Bare (non-interface) function imports are provided under `default`
const IMPORTS = { double: { default: (x: number) => x * 2 } };

async function compileImportedCore() {
    return WebAssembly.compile(await parse(await readFile(CORE_MODULE_PATH, 'utf8')));
}

/**
 * Build a `getCoreModule` which only resolves the imported core, by its
 * component import name. The fixture embeds no cores of its own, so any other
 * request is a bug.
 */
function coreModuleLoader(importedCore: WebAssembly.Module) {
    const requested: string[] = [];
    const load = (name: string) => {
        requested.push(name);
        if (name === CORE_IMPORT_NAME) {
            return importedCore;
        }
        throw new Error(`unexpected core module request [${name}]`);
    };
    return { load, requested };
}

suite('imported core modules', () => {
    test('async instantiation resolves imported core via getCoreModule', async () => {
        const importedCore = await compileImportedCore();
        const { esModule, cleanup } = await setupAsyncTest({
            component: {
                name: 'imported-core-module-async',
                path: COMPONENT_PATH,
                skipInstantiation: true,
            },
        });

        try {
            const { load, requested } = coreModuleLoader(importedCore);
            const instance = await esModule.instantiate(async (name: string) => load(name), IMPORTS);
            assert.deepEqual(requested, [CORE_IMPORT_NAME]);
            assert.strictEqual(instance.add(3, 4), 10);
            assert.strictEqual(instance.add(-5, 1), -9);
        } finally {
            await cleanup();
        }
    });

    test('sync instantiation resolves imported core via getCoreModule', async () => {
        const importedCore = await compileImportedCore();
        const { esModule, cleanup } = await setupAsyncTest({
            component: {
                name: 'imported-core-module-sync',
                path: COMPONENT_PATH,
                skipInstantiation: true,
            },
            jco: {
                transpile: {
                    extraArgs: {
                        instantiation: 'sync',
                    },
                },
            },
        });

        try {
            const { load, requested } = coreModuleLoader(importedCore);
            const instance = esModule.instantiate(load, IMPORTS);
            assert.deepEqual(requested, [CORE_IMPORT_NAME]);
            assert.strictEqual(instance.add(3, 4), 10);
        } finally {
            await cleanup();
        }
    });

    test('transpilation without instantiation mode is rejected', async () => {
        const componentBytes = await readComponentBytes(COMPONENT_PATH);
        let error: unknown;
        try {
            await transpileBytes(componentBytes, {
                name: 'imported-core-module-esm',
                outDir: join(fileURLToPath(new URL('./output', import.meta.url)), 'imported-core-module-esm'),
            });
        } catch (err) {
            error = err;
        }
        assert.match(String(error), /requires instantiation mode/);
    });

    test('callback of an imported core is promising only if the core may suspend', async () => {
        const { files } = await transpileBytes(await readComponentBytes(CALLBACK_COMPONENT_PATH), {
            name: 'imported-core-callback',
            outDir: join(fileURLToPath(new URL('./output', import.meta.url)), 'imported-core-callback'),
            instantiation: 'async',
            asyncMode: 'jspi',
            minify: false,
        });
        const [, source] = Object.entries(files).find(([name]) => name.endsWith('imported-core-callback.js'))!;
        const js = new TextDecoder().decode(source);

        // Map each imported core's instance (`exportsN`) to its import name
        const instances = new Map<string, string>();
        for (const [, instance, name] of js.matchAll(/exports: (exports\d+) \}.*?getCoreModule\('([^']+)'\)/g)) {
            instances.set(name, instance);
        }
        assert.hasAllKeys(Object.fromEntries(instances), ['waits-core', 'plain-core']);

        // `waits-core` is given `waitable-set.wait`, so its callback may suspend
        const waits = instances.get('waits-core');
        assert.include(js, `WebAssembly.promising(${waits}.run_cb)`);

        // `plain-core` is given nothing that suspends, so its callback runs directly
        const plain = instances.get('plain-core');
        assert.notInclude(js, `WebAssembly.promising(${plain}.run_cb)`);
        assert.include(js, `Object.assign(${plain}.run_cb, { _jcoMaySuspend: false })`);
    });

    test('callback reaching a JSPI import through an imported shim table is promising', async () => {
        const { files } = await transpileBytes(await readComponentBytes(SHIM_CALLBACK_COMPONENT_PATH), {
            name: 'imported-shim-lowered-callback',
            outDir: join(fileURLToPath(new URL('./output', import.meta.url)), 'imported-shim-lowered-callback'),
            instantiation: 'async',
            asyncMode: 'jspi',
            asyncImports: ['host-call'],
            minify: false,
        });
        const [, source] = Object.entries(files).find(([name]) => name.endsWith('imported-shim-lowered-callback.js'))!;
        const js = new TextDecoder().decode(source);

        const main = js.match(/exports: (exports\d+) \}.*?getCoreModule\('main-core'\)/)?.[1];
        assert.ok(main, 'main core should be instantiated via getCoreModule');
        assert.include(js, `WebAssembly.promising(${main}.run_cb)`);
    });
});
