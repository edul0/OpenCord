# Orbit Chat

Reconstrução independente do fluxo de chat de texto do Discord. O servidor HTTP, o modelo, o armazenamento e a geração do HTML são em Rust (edição 2021, sem crates externas). CSS cuida do layout e JavaScript do navegador abre os diálogos, trata a tecla Enter e atualiza o histórico entre abas.

## Executar

Com [Rust e Cargo](https://rustup.rs/) instalados, extraia o ZIP e abra um terminal na pasta que contém o `Cargo.toml`:

```powershell
cargo run --offline
```

Abra [http://127.0.0.1:8787](http://127.0.0.1:8787). Os dados ficam em `orbit.log` na pasta de execução. Para usar outro arquivo: `cargo run --offline -- outro.log`.

## Experimentar

1. Abra **#geral** no servidor Laboratório e mande uma mensagem. Enter envia e Shift+Enter adiciona uma linha.
2. Abra o mesmo canal em outra aba e mande uma mensagem com outro nome. O histórico da primeira aba se atualiza em cerca de dois segundos.
3. Use **+** na coluna de servidores para criar um servidor com seu próprio **#geral**. Use **+** ao lado de **Canais de texto** para criar outro canal.
4. Clique em **Perfil** no compositor para definir foto de perfil (inclui GIF por URL) e banner por URL.
5. Pare com Ctrl+C e execute novamente. Volte ao canal para conferir a persistência.

## Observações e decisões

| Comportamento de referência | Implementação no Orbit |
| --- | --- |
| Servidor reúne canais | A barra esquerda troca o servidor e abre seu canal geral |
| Selecionar um canal muda a área principal | Cada canal tem URL e histórico próprios |
| O compositor envia texto ao canal ativo | Um formulário grava no histórico e volta ao canal |
| Novas mensagens aparecem no canal | O navegador consulta o histórico periodicamente |

As observações vieram da documentação pública do Discord. O [guia REA](https://github.com/inematds/rea-engenharia-reversa) serviu de referência para documentar o comportamento e compará-lo com a implementação. Este recorte foi feito sem análise de binário. Referências: [guia do iniciante](https://support.discord.com/hc/pt-br/articles/360045138571), [canais de texto](https://support.discord.com/hc/pt-br/articles/4412085582359) e [envio de mensagens](https://support.discord.com/hc/pt-br/articles/360034632292).

O protótipo é local e o nome de exibição é informado pelo usuário em cada aba. Autenticação, voz, vídeo, anexos, permissões e mensagens diretas estão fora do escopo desta versão.
