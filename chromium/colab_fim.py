"""Roda numa célula do Colab, com o Drive montado, enquanto colab.sh compila.

Escreve o progresso no Drive, refaz colab.sh se ele parar, copia o pacote e desliga a máquina.
"""
import os, shutil, subprocess, time

M, LOG, DRIVE = '/content/m', '/content/log.txt', '/content/drive/MyDrive/navegador-motor'
ZIP = f'{M}/motor-win64.zip'
CARENCIA = 3600  # segundos para alguém corrigir uma falha antes de desligar


def rodando():
    return subprocess.run(['pgrep', '-f', '^bash /content/nav/chromium/(colab|ponto).sh'], capture_output=True).returncode == 0


def progresso(nota=''):
    fim = subprocess.run(['tail', '-c', '3000', LOG], capture_output=True, text=True, errors='replace').stdout
    falhas = subprocess.run(['grep', '-A25', '-m8', 'FAILED:', LOG], capture_output=True, text=True, errors='replace').stdout
    texto = f"{time.strftime('%d/%m %H:%M:%SZ', time.gmtime())} {nota}\n{fim}\n== falhas\n{falhas[:20000]}"
    with open(f'{DRIVE}/progresso.txt', 'w') as f:
        f.write(texto)
    print(texto[:160].replace('\n', ' '), '...', fim.strip()[-90:], flush=True)


def principal():
    os.makedirs(DRIVE, exist_ok=True)
    # Refaz quando chega correção nova no repositório; a primeira vez, sempre.
    versao, parado = None, None
    while not os.path.exists(ZIP + '.sha256') or rodando():
        if rodando():
            parado = None
        else:
            subprocess.run(['git', '-C', '/content/nav', 'pull', '-q'])
            nova = subprocess.check_output(['git', '-C', '/content/nav', 'rev-parse', 'HEAD'], text=True)
            if nova != versao:
                versao = nova
                subprocess.Popen('setsid nohup bash /content/nav/chromium/colab.sh >> /content/log.txt 2>&1',
                                 shell=True, env={**os.environ, 'XWIN_ACCEPT_LICENSE': 'true'})
            else:
                parado = parado or time.time()
                if time.time() - parado > CARENCIA:
                    break
        progresso('PARADO, espera correção' if parado else 'rodando')
        time.sleep(120)
    if os.path.exists(ZIP + '.sha256'):
        for f in (ZIP, ZIP + '.sha256'):
            shutil.copy(f, DRIVE)
    shutil.copy(LOG, DRIVE)
    progresso('FIM')
    from google.colab import drive, runtime
    drive.flush_and_unmount()
    time.sleep(900)  # tempo de conferir a cópia no Drive antes de perder a máquina
    runtime.unassign()


principal()
