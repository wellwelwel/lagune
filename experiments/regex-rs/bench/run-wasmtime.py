"""Runs a WASI build of a Rust harness under Wasmtime, to tell an engine problem from a problem in the module"""
import os, sys, time
from wasmtime import Engine, Linker, Module, Store, WasiConfig

wasm, corpus, output = sys.argv[1:4]
engine = Engine()
linker = Linker(engine)
linker.define_wasi()
config = WasiConfig()
config.argv = ['harness', corpus]
config.preopen_dir(os.path.dirname(corpus), os.path.dirname(corpus))
config.stdout_file = output
config.inherit_stderr()
store = Store(engine)
store.set_wasi(config)
instance = linker.instantiate(store, Module.from_file(engine, wasm))
started = time.perf_counter()
try:
    instance.exports(store)['_start'](store)
    print(f"ok in {time.perf_counter() - started:.1f} s")
except Exception as error:
    print('trapped:', str(error)[:400])
