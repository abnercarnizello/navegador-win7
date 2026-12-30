# navegador-win7

Navegador enxuto para um PC com Windows 7 e 2 GB de RAM, feito para abrir poucos destinos fixos: um sistema web e geradores de laudo em HTML guardados no próprio PC.

Uma barra em Rust (2,4 MB de memória) fica no topo da tela com um botão por destino. O que desenha as páginas é um motor pronto, o [Supermium](https://github.com/win32ss/supermium), um Chromium atual mantido para o Windows 7. O motor não vem no pacote: baixa-se da página oficial dele.

## O que ele faz

- **Um botão por destino**, cada um numa janela sem abas nem barra de endereço.
- **Copiar com formatação:** quando a página copia HTML, a barra acrescenta RTF. Negrito e título centralizado chegam também a editores que só aceitam texto rico.
- **Laudo em RTF direto na área de transferência:** arquivos `LaudoMicromed_*.rtf` baixados pela página vão para a área e saem da pasta Downloads.
- **Menos memória:** um processo por site, sem extensões, sincronização nem serviços de fundo, e impressão pela caixa do Windows.
- **Limpeza ao sair:** apaga o cache; com `apagar_tudo_ao_sair = sim`, apaga também login e rascunhos.
- **Privacidade:** senhas e textos digitados não são guardados, salvo se o `navegador.ini` disser que sim. A barra não usa a rede.

## Instalar

O pacote está na pasta [baixar](baixar). O passo a passo está no [LEIA-ME](pacote/LEIA-ME.txt) que vem dentro dele. Quem monta o zip é o GitHub Actions, com `ferramentas/empacota.sh`, e o teste de ponta a ponta roda também com ele.

Vão dois programas do mesmo código: `Navegador.exe`, ligado pelo MinGW, e `Navegador2.exe`, pelo compilador da Microsoft. Se nada abrir, `SE-NAO-ABRIR.bat` testa os dois e mostra o motivo, e `ABRIR-SEM-BARRA.bat` abre os destinos direto no motor. O programa anota as etapas em `registro.txt`, sem endereços nem nomes de arquivo.

## Segurança

- O Windows 7 não recebe correções da Microsoft desde 2020 (2023 com suporte pago). Nenhum navegador resolve isso.
- O sandbox do motor fica ligado. As correções chegam pelo Supermium, que depende de poucas pessoas: atualize a pasta `motor` a cada versão nova.
- Não há bloqueio de sites. Sem barra de endereço, só se sai dos destinos por um link da própria página.

## Medição

Duas janelas abertas, uma agenda com 600 linhas e um gerador de laudo, depois de 45 s. Medido num Windows Server 2025 com 16 GB: serve para comparar as opções entre si, não para prever os números de um Windows 7 com 2 GB.

| Motor (32 bits) | Processos | Memória privada | Na RAM |
|---|---:|---:|---:|
| Supermium 150 R4, como a barra abre | 7 | 209 MB | 130 MB |
| Supermium 150 R4, padrão | 8 a 9 | 233 MB | 142 MB |
| Firefox ESR 115.47, com as preferências daqui | 7 | 588 MB | 346 MB |
| Firefox ESR 115.47, padrão | 12 a 13 | 752 MB | 385 MB |

Ou seja: quem economiza é o motor. A barra tira uns 10% do Supermium puro; o que ela acrescenta é a cópia formatada, os botões e a limpeza.

Sem aceleração de vídeo (`--disable-gpu`) o Supermium fica em 115 MB na RAM, mas passa o desenho para o processador. Num PC lento isso tende a pesar mais do que os 15 MB, então ficou de fora.

## Desenvolver

Precisa do Rust nightly (o alvo do Windows 7 compila a própria `std`) e do MinGW de 32 bits com binutils 2.45 ou mais novo (o 2.41, do Ubuntu 24.04, gera um exe que cai ao abrir; `ferramentas/confere_win7.py` acusa).

```
rustup toolchain install nightly --component rust-src
sudo apt install gcc-mingw-w64-i686
cargo +nightly test
cargo +nightly build --release --target i686-win7-windows-gnu -Zbuild-std=std,panic_abort
python3 ferramentas/confere_win7.py target/i686-win7-windows-gnu/release/navegador.exe
```

- `src/barra.rs`: a barra (AppBar do Windows). `src/janelas.rs`: processos e janelas do motor. `src/motor.rs`: perfil e abertura do motor. `src/area.rs` e `src/rtf.rs`: área de transferência e conversão de HTML para RTF. `src/app.rs`: junta tudo.
- `ferramentas/confere_win7.py`: reprova o exe que importa função posterior ao Windows 7 SP1, usa AVX ou sai sem ASLR e DEP. A lista de funções vem dos metadados oficiais da Microsoft.
- `src/registro.rs`: registro das etapas, aviso de queda e vigia de travamento. `ferramentas/falhas.ps1` testa isso e os dois `.bat`.
- `ferramentas/fumaca.ps1`: teste de ponta a ponta num Windows com área de trabalho, a cada push, com o motor de verdade. Os prints ficam no ramo `prints`.
- O Firefox ESR 115 também serve de motor (basta pôr a pasta dele em `motor`), mas não entende parte do CSS de sites atuais, e a Mozilla só promete correções no Windows 7 até março de 2027.

Licença MIT, para o código deste repositório. O motor tem licença própria.
