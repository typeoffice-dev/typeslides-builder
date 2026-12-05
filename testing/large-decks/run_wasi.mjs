// Usage: node run_wasi.mjs <module.wasm> <dir> <arg>...
// Runs a wasm32-wasip1 command with <dir> preopened at the same path, so its arguments name
// files there as they are named on the host. Prints the module's output; exits with its code.
import { readFile } from "node:fs/promises";
import { WASI } from "node:wasi";
import { argv, exit } from "node:process";

const [module, dir, ...args] = argv.slice(2);
const wasi = new WASI({ version: "preview1", args: [module, ...args], preopens: { [dir]: dir } });
const instance = await WebAssembly.instantiate(await WebAssembly.compile(await readFile(module)), wasi.getImportObject());
exit(wasi.start(instance));
