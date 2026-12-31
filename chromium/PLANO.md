# Compilar o motor no GitHub, de graça

**Cabe**, em etapas encadeadas de até 6 h: 1 canário + 4 a 6 etapas (estimativa), cerca de 1 a 2 dias corridos, com folga para 10 etapas. Nada foi executado: o fluxo foi escrito e conferido só por sintaxe e por uma simulação em Linux com arquivos de mentira.

## O que é compilado

Chromium 150.0.7871.323, alvo `chrome`, 64 bits, com as partes que não fazem falta desligadas (`args.gn`) e dois grupos de patches:

1. **Windows 7** (`patches/win7.json`): 321 patches do [Chromium for Windows 7 REWORK](https://github.com/e3kskoy7wqk/Chromium-for-windows-7-REWORK), buscados no commit fixado. Quase todos desfazem mudanças que tiraram o Windows 7 do Chromium. Dos 318 que levam o hash de um commit, 268 existem no repositório oficial, com o mesmo título; os outros 50 têm título de commits de componentes, como Skia, BoringSSL e libvpx. Nenhum acrescenta endereço de internet que não seja comentário ou licença. O repositório não traz arquivo de licença, por isso não é copiado aqui.
2. **Nossos** (`patches/series`): armazenamento dentro do processo principal, sem os processos de relatório de falha, reserva menor de memória do V8 (trecho publicado pelo Supermium) e um ajuste para a versão .323.

**Por que não só os patches do Supermium:** os da versão 150 aplicam, mas não bastam. Dois quebram a compilação e a camada que supre as funções ausentes no Windows 7 (`pwrp_k32.dll`, `p_ntd.dll` e outras) não tem código público.

Conferido sem compilar: 274 patches do Windows 7 entram na .323; 40 mexem em componentes que só chegam no canário; 7 são pulados (SwiftShader antigo e um auxiliar de 32 bits que vem com um .exe pronto).

## Etapas

| Etapa | Faz | Duração | Guarda |
|---|---|---|---|
| 0, canário | clona o Chromium, sincroniza, aplica os patches, `gn gen`, compila `base`, `sandbox`, `chrome_elf` e `sbox_unittests.exe`, roda o teste, confere se pedem função posterior ao Windows 7 | 3 a 5 h (est.) | `fonte` 8 a 15 GB (est.), `saida-0` |
| 1 a 10 | restaura, ninja até o minuto 285, guarda | até 5h55 cada | `saida-N` 3 a 12 GB (est.) |
| a que terminar | empacota | - | `motor-win64` (30 dias) |
| fumaça | SHA-256, funções do Windows, memória com duas páginas, `ferramentas/fumaca.ps1` | 30 min no máximo | `fumaca-motor` |

- As etapas que sobram são puladas. O tamanho real de cada pacote e o disco livre saem no resumo do job.
- **Uso:** 1) `modo=canario`; 2) se ficar verde, `modo=completo`, `retomar_da_etapa=1`, com o número dessa execução em `run_fonte` e `run_saida`.
- **Erro de compilação:** o ninja segue até 200 erros, o progresso é guardado e a execução para. Ponha a correção num patch novo no fim da `series` e retome da etapa seguinte. Mudar um patch antigo é recusado: exige recomeçar da 0.
- **Prazo de retomada:** `saida-N` dura 5 dias e `fonte` 10.

## De onde vem a estimativa

Referência: ungoogled-chromium-windows, x64, mesma máquina gratuita, completo (ThinLTO, PGO, instalador, chromedriver), [histórico público](https://github.com/ungoogled-software/ungoogled-chromium-windows/actions/workflows/build-x64.yml), 25 execuções de 04/09 a 18/12/2026:

- 22 deram certo, 2 falharam em 35 min, 1 foi cancelada. A última, de 18/12, deu certo em 32h25.
- Mediana 38 h. 15 das 22 levaram de 32 a 46 h; 7 levaram de 8 a 22 h, talvez por serem reexecuções parciais (não confirmado).
- Desenho: até 16 etapas, `ninja -j 2` por 4,5 h (3,5 h na versão 150), e a pasta `src` inteira vai de uma etapa à outra em um zip com hora exata.
- Não consegui abrir as páginas de cada execução: a API do GitHub não está liberada nesta sessão e a leitura de páginas estava no limite. **Número real de etapas e tamanho do pacote deles: não vistos.** Pela conta, 38 a 40 h dão umas 7 etapas, cerca de 31 h de ninja.

Nossa conta (estimativa): 31 h, dividido por 1,3 a 1,7 (`-j 4` em vez de 2), vezes 0,70 a 0,85 (sem ThinLTO, instalador, chromedriver e partes cortadas) = 13 a 20 h de ninja. Com cerca de 4 h úteis por etapa, 4 a 6 etapas. Se o `-j 4` não render nada, 7.

## Limites e como o plano cabe neles

| Limite | Valor | Aqui |
|---|---|---|
| Por job | 6 h | ninja interrompido aos 285 min, 70 min para guardar |
| Por execução | 35 dias | 1 a 2 dias |
| Máquina | 4 vCPU, 16 GB, 14 GB garantidos | a imagem [windows-2022 tem disco de 256 GB](https://github.com/actions/runner-images/blob/main/images/windows/templates/locals.windows.pkr.hcl); a windows-2025, 150. O espaço livre não é prometido por escrito; o ungoogled compila em `C:` sem apagar nada. A etapa 0 mede |
| Ligação da `chrome.dll` | com ThinLTO o Chromium reserva 45 GB por ligação; sem, 6 GB ([concurrent_links.gni](https://github.com/chromium/chromium/blob/150.0.7871.323/build/toolchain/concurrent_links.gni)) | `use_thin_lto=false` |
| Cache | 10 GB por repositório | não usado: o progresso vai em artifacts |
| Artifacts | 500 por job; tamanho não documentado. 500 MB de armazenamento no plano Free | a [página de cobrança](https://docs.github.com/en/billing/concepts/product-billing/github-actions) mede armazenamento só em repositório privado e bloqueia, sem cobrar, quem não tem cartão. Que o público fique de fora é leitura nossa. O ungoogled guarda a árvore inteira assim, com 4 dias de validade |
| Uso aceitável | proíbe atividade alheia ao projeto e carga "desproporcional ao benefício" | compilar o próprio projeto é o uso previsto; por isso só começa à mão e uma execução por vez |

Fontes: [limites](https://docs.github.com/en/actions/reference/limits), [máquinas](https://docs.github.com/en/actions/reference/github-hosted-runners-reference), [cobrança](https://docs.github.com/en/billing/concepts/product-billing/github-actions), [uso gratuito](https://docs.github.com/en/actions/concepts/billing-and-usage), [termos](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features), [upload-artifact](https://github.com/actions/upload-artifact#limitations).

## Windows ou Linux

**Windows.** Compilar do Linux exige empacotar o Visual Studio e o SDK numa máquina Windows e entregar esse pacote ao Linux ([win_cross.md](https://chromium.googlesource.com/chromium/src/+/main/docs/win_cross.md)). Num repositório público o pacote ficaria exposto. A alternativa, uma ferramenta de terceiros que baixa o SDK em cada job, traz mais uma dependência. Além disso, o Linux não compila `.asm` e o Crashpad fica sem funcionar.

- **SDK:** o Chromium 150 fixa `10.0.26100.0` em `build/vs_toolchain.py`; o documento pede a revisão 26100.7705. A imagem [windows-2022](https://github.com/actions/runner-images/blob/main/images/windows/Windows2022-Readme.md) traz VS 2022 17.14 com o componente 26100 e ATL; a revisão exata não está no README. O ungoogled 150 compilava com essa imagem sem instalar SDK. O 28000 só passou a ser instalado por eles na versão 153.
- **Biblioteca C:** a do SDK 26100 pede funções ausentes no Windows 7. `motor.py` põe a do 22621 no lugar, em cada máquina; as duas já vêm na imagem.
- **Nada da Microsoft vai para artifact:** o `gn` copia runtimes e depuradores para `out/`. `motor.py guardar` tira pelo nome e pelo fabricante gravado no arquivo, confere o zip e a etapa seguinte repõe da própria máquina. Cabeçalhos pré-compilados ficam desligados porque levam trechos do SDK dentro.
- **Exceção no pacote final:** `d3dcompiler_47.dll`, que fica na pasta de redistribuíveis do SDK e o Chrome também distribui. Conferir a licença do SDK.

### Via rápida: Linux de muitos núcleos

`colab.sh` compila do Linux para o Windows numa máquina alugada (Colab, 12 núcleos ou mais, 100 GB de disco), com o mesmo `args.gn` e os mesmos patches. Quem roda aceita a licença da Microsoft: o [xwin](https://github.com/Jake-Shadle/xwin) baixa CRT e SDK só para aquela máquina, e nada disso entra no repositório nem no pacote. Marcos em `m/marcos`: rodar de novo continua de onde parou. `d3dcompiler_47.dll` fica de fora do pacote e vem da pasta do motor atual.

## O que encurta

| Opção | Decisão |
|---|---|
| `use_thin_lto=false`, `chrome_pgo_phase=0` | sim. É o que mais pesa; custa desempenho no uso |
| `symbol_level=0` | sim, disco e ligação |
| `is_official_build=true` | mantido: tira verificações de depuração; não atrasa sem LTO e PGO |
| sccache | não: é ferramenta de fora da lista, e o progresso guardado já evita recompilar |
| siso | não: sem servidor remoto não há ganho comprovado, e só o ninja tem histórico neste esquema |
| Repartir em 20 máquinas ao mesmo tempo | possível em teoria, mas juntar o estado do ninja não foi provado |

## Tudo o que é baixado

| Servidor | O quê | Licença |
|---|---|---|
| chromium.googlesource.com e outros `*.googlesource.com` (android, aomedia, boringssl, dawn, pdfium, quiche, skia, swiftshader, webrtc) | Chromium 150.0.7871.323, dependências do `DEPS`, depot_tools | BSD e livres variadas (MIT, Apache, LGPL no FFmpeg) |
| chrome-infra-packages.appspot.com, que entrega por storage.googleapis.com | gn, ninja, Python e git do depot_tools, 7-Zip, WTL, SDK do WebView2 | livres; WTL e WebView2 são da Microsoft, a conferir |
| storage.googleapis.com / commondatastorage.googleapis.com | clang/LLVM 23, Rust (413 MB), `rc.exe` do Chromium, Node.js, gsutil, dados pequenos | Apache, MIT |
| pypi.org | nada previsto: os Python do Google podem buscar pacotes no CIPD | - |
| github.com | actions `checkout`, `upload-artifact`, `download-artifact`, fixadas por SHA | MIT |
| Microsoft | nada: Visual Studio e SDK já estão na máquina | licença do Visual Studio Enterprise da imagem do GitHub |
| github.com/e3kskoy7wqk/Chromium-for-windows-7-REWORK | 321 patches do Windows 7, no commit fixado | sem arquivo de licença; são trechos do Chromium (BSD) e dos componentes |

A fonte e os binários do Google são reenviados ao artifact público `fonte`. Instaladores fechados do Chrome (`updater/chrome_win_*`) e o Screen AI não são baixados.

## Não provado

1. Os patches aplicarem na 150.0.7871.323 e o `gn gen` aceitar o conjunto. O canário responde.
2. `depot_tools\bootstrap\win_tools.bat` com versão fixa: o servidor não é acessível daqui, o nome do arquivo é de memória. Falharia nos primeiros minutos.
3. A biblioteca padrão do Rust do Google pode pedir funções do Windows 10. O canário confere a importação direta; a carga dinâmica só um Windows 7 mostra.
4. `d3dcompiler_47.dll` do SDK 26100 depende do UCRT do sistema: em Windows 7 sem a atualização do UCRT ela não carrega ([documento](https://github.com/chromium/chromium/blob/150.0.7871.323/docs/windows_build_instructions.md)). O 22621 traz outra que não depende.
5. Os 40 patches de componentes entrarem, e o conjunto compilar na .323: o autor publica para a .253.
6. A imagem do GitHub muda toda semana. Se mudar no meio e trouxer outro compilador, o script avisa e boa parte pode ser recompilada.
7. `-j 4` com 16 GB: se faltar memória, há a opção 3 ou 2.
8. **Não existe Windows 7 no GitHub.** A fumaça roda em Windows Server 2022. Abrir no 7 só se prova na máquina real.
