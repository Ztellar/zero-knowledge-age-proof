// Loads prover/verifier-wasm, the Rust verifier compiled to WebAssembly, and calls it.
// The module imports nothing; its interface is documented in prover/verifier-wasm/src/lib.rs.

interface Exports {
  memory: WebAssembly.Memory
  alloc(len: number): number
  dealloc(ptr: number, len: number): void
  verify(request: number, requestLen: number, result: number): number
}

/** Bytes the module writes to its result buffer (`RESULT_LEN` in Rust). */
export const RESULT_LEN = 38

let compiledModule: Promise<WebAssembly.Module> | undefined
let instancePromise: Promise<Exports> | undefined

/**
 * Loads the WebAssembly module. Optional on Node, where `verifyAge` loads the copy shipped in
 * the package on first use. Elsewhere, pass the module or its bytes (`age_verifier.wasm`).
 */
export function initVerifier(source?: WebAssembly.Module | BufferSource): Promise<void> {
  compiledModule ??= compile(source)
  instancePromise ??= compiledModule.then(instantiateModule)
  return instancePromise.then(() => undefined)
}

async function compile(source?: WebAssembly.Module | BufferSource): Promise<WebAssembly.Module> {
  if (source instanceof WebAssembly.Module) return source
  const bytes: BufferSource =
    source === undefined
      ? await (await import('node:fs/promises')).readFile(new URL('./age_verifier.wasm', import.meta.url))
      : source
  return WebAssembly.compile(bytes)
}

async function instantiateModule(module: WebAssembly.Module): Promise<Exports> {
  const instance = await WebAssembly.instantiate(module, {})
  return instance.exports as unknown as Exports
}

function getInstance(): Promise<Exports> {
  compiledModule ??= compile()
  instancePromise ??= compiledModule.then(instantiateModule)
  return instancePromise
}

/** Runs the module's `verify` on an encoded request; returns its status and result bytes. */
export async function runVerify(request: Uint8Array): Promise<{ status: number; result: Uint8Array }> {
  const wasm = await getInstance()
  let requestPtr = 0
  let resultPtr = 0
  let trapped = false
  try {
    requestPtr = wasm.alloc(request.length)
    resultPtr = wasm.alloc(RESULT_LEN)
    if (requestPtr === 0 || resultPtr === 0) {
      throw new Error('verifier module failed to allocate memory')
    }
    new Uint8Array(wasm.memory.buffer, requestPtr, request.length).set(request)
    const status = wasm.verify(requestPtr, request.length, resultPtr)
    // Copy out: the view is over memory the module may grow or reuse.
    const result = new Uint8Array(wasm.memory.buffer, resultPtr, RESULT_LEN).slice()
    return { status, result }
  } catch (err) {
    // Discard the instance on any WASM trap/OOM so a corrupted allocator cannot poison later calls.
    trapped = true
    instancePromise = undefined
    throw err
  } finally {
    if (!trapped) {
      try {
        if (resultPtr !== 0) wasm.dealloc(resultPtr, RESULT_LEN)
        if (requestPtr !== 0) wasm.dealloc(requestPtr, request.length)
      } catch {
        instancePromise = undefined
      }
    }
  }
}
