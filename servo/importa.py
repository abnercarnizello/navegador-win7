"""Falha se o motor pede ao Windows algo que o 7 não tem. Uso: importa.py <pasta de confere_importacoes.py> <pasta das listas> <arquivo>..."""
import re, sys
from pathlib import Path

sys.path.insert(0, sys.argv[1])
from confere_importacoes import PE, le_lista

# As listas marcam a ws2_32 inteira como do 8.1. Estas existem desde o XP; a GetHostNameW, do 8, fica de fora.
WS2 = set("""WSAGetLastError WSAIoctl WSARecv WSARecvFrom WSASend WSASendTo WSASendMsg WSASocketW WSAStartup WSACleanup WSADuplicateSocketW
accept bind closesocket connect freeaddrinfo getaddrinfo getpeername getsockname getsockopt ioctlsocket listen recv recvfrom select send
sendto setsockopt shutdown socket""".split())
DO_7 = {("d3d11.dll", "D3D11CreateDevice"), ("d3d9.dll", "Direct3DCreate9")}
POS_7_FORA_LISTA = {
    ("bcryptprimitives.dll", "ProcessPrng"),
    ("ntdll.dll", "NtCreateLowBoxToken"),
    ("combase.dll", "CoTaskMemFree"),
    ("combase.dll", "CoCreateFreeThreadedMarshaler"),
    ("combase.dll", "CoIncrementMTAUsage"),
}
listas = Path(sys.argv[2])
antes, depois = le_lista(listas / "apis_ate_win7.txt"), le_lista(listas / "apis_pos_win7.txt")
ruim = 0
for a in map(Path, sys.argv[3:]):
    ao_lado = {p.name.lower() for p in a.parent.iterdir()}
    pe = PE(a.read_bytes())
    if pe.versao > (6, 1):
        print(f"{a.name}: cabeçalho pede Windows {pe.versao[0]}.{pe.versao[1]} FALTA NO 7")
        ruim = 1
    for dll, f, adiada in pe.importa():
        if dll in ao_lado or (dll, f) in antes or (dll, f) in DO_7 or (dll == "ws2_32.dll" and f in WS2) or f.startswith("D3DPERF_"):
            continue
        falta = (dll, f) in depois or (dll, f) in POS_7_FORA_LISTA or bool(re.match(r"(api|ext)-ms-", dll))
        ruim |= bool(falta)
        print(f"{a.name}: {dll}!{f} {'FALTA NO 7' if falta else 'fora das listas'}{' (carga adiada)' if adiada else ''}")
sys.exit(ruim)
