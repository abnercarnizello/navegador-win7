"""Falha se algo que entra no motor compila C, C++ ou assembly, ou traz código de máquina pronto. Usa o conferidor do Sanderling. Uso: so_rust.py"""
import importlib.util, pathlib, sys

aqui = pathlib.Path(__file__).resolve().parent / "motor"
spec = importlib.util.spec_from_file_location("rust_only", aqui / "base/packaging/rust_only.py")
r = importlib.util.module_from_spec(spec); spec.loader.exec_module(r)
cargo = r.cargo
r.ROOT, r.SYSTEMS = aqui, {"Windows": "x86_64-pc-windows-msvc"}
r.cargo = lambda *a: cargo(*("motor-rust" if x == "sanderling" else x for x in a))
r.main()
