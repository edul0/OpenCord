# Orbit Chat — histórico da versão inicial

Para executar e publicar a versão Viscall, consulte o [README atual](README.md). As instruções abaixo descrevem o protótipo anterior.

## Pedido original

Recriar o fluxo do Discord em Rust como projeto de engenharia reversa. A referência inicial foi o [guia REA em português](https://github.com/inematds/rea-engenharia-reversa). O primeiro recorte escolhido foi chat de texto local. O usuário pediu para rodar e visualizar o projeto, transferir o contexto para outra máquina e criar um repositório no GitHub.

## O que foi feito

- Implementação independente em Rust 2021, sem crates externas. O Rust implementa o servidor HTTP, o modelo, a persistência e a geração do HTML. CSS e JavaScript implementam a interface no navegador.
- Servidor inicial **Laboratório** com os canais **#geral** e **#projetos**. É possível criar servidores, criar canais, escolher nome de exibição e enviar mensagens. O histórico é separado por canal.
- O navegador consulta o histórico cerca de a cada dois segundos. Enter envia, Shift+Enter adiciona linha.
- A versão Rust usa um diário local `orbit.log` para persistência. O diário e o diretório de compilação ficam fora do controle de versão.
- Uma prévia temporária em Node.js reutilizou o HTML, CSS e JavaScript do projeto e foi aberta no navegador. Os dados dessa prévia ficam em memória e desaparecem ao parar o processo. O código da prévia está em `work/orbit-preview.cjs` na máquina original, fora do projeto Rust.
- A compilação e a execução do backend Rust ficaram pendentes. O compilador não estava disponível no ambiente original e a rede do terminal bloqueou o download. Foi possível conferir a sintaxe do JavaScript e o conteúdo do ZIP.

## Código e execução

[Orbit_Chat_Rust.zip](https://chatgpt.com/library?file_id=libfile_b581b082b81881919dea18f47c10d489&account_id=personal) contém a versão inicial do código. Extraia o arquivo e abra um terminal na pasta `orbit-chat`.

Com [Rust e Cargo](https://rustup.rs/) instalados:

```powershell
cargo fmt --check
cargo check --offline
cargo run --offline
```

O primeiro comando serve para revisar a formatação. Caso a versão inicial tenha diferenças, rode `cargo fmt` e confira o diff. Abra [http://127.0.0.1:8787](http://127.0.0.1:8787). Se a prévia em Node estiver usando a mesma porta, encerre a prévia antes de iniciar o Rust.

| Arquivo | Função |
| --- | --- |
| `src/main.rs` | Servidor local, rotas HTTP e formulários |
| `src/model.rs` | Servidores, canais, mensagens, validação e diário |
| `src/view.rs` | Renderização HTML e escape de conteúdo |
| `src/orbit.css` | Layout da interface |
| `src/orbit.js` | Diálogos, compositor e atualização do histórico |

## Verificação na outra máquina

1. Abra **#geral**, envie uma mensagem com acentos, emoji e uma quebra de linha.
2. Abra o canal em outra aba, envie uma mensagem e confira a atualização do histórico na primeira.
3. Crie um servidor e um canal. Confirme que mensagens de canais diferentes aparecem apenas nos respectivos históricos.
4. Pare com Ctrl+C, execute novamente e confira se servidores, canais e mensagens voltaram.
5. Se houver erro de compilação ou falha no fluxo, corrija no projeto Rust e repita a verificação.

## Referências e escopo

O guia REA orientou a abordagem. Os comportamentos reproduzidos foram extraídos da documentação pública do Discord. Nesta etapa não houve uso do REA/Ghidra sobre um binário. O projeto é local. Autenticação, voz, vídeo, anexos, permissões e mensagens diretas ainda estão fora do escopo.

- [Guia REA](https://github.com/inematds/rea-engenharia-reversa)
- [Guia do iniciante do Discord](https://support.discord.com/hc/pt-br/articles/360045138571)
- [Canais de texto do Discord](https://support.discord.com/hc/pt-br/articles/4412085582359)
- [Envio de mensagens](https://support.discord.com/hc/pt-br/articles/360034632292)

## Instrução para continuar com outro assistente

> Continue o Orbit Chat usando o código Rust existente. Comece compilando e rodando o backend real e verificando criação de servidores e canais, envio de mensagens e persistência após reiniciar. Preserve o fluxo de chat em português e anote o que foi realmente testado.

## Publicação no GitHub

Na máquina original, a página de criação do GitHub pediu login. Para publicar em outra máquina, entre no GitHub e crie um repositório vazio chamado `orbit-chat` com a visibilidade desejada. Se estiver usando o ZIP, copie este Markdown para a pasta extraída e inicialize o Git nela antes de fazer o push.

```powershell
git init -b main
git add .gitignore Cargo.toml README.md CONTINUIDADE.md src
git commit -m "Implementa a versão inicial do Orbit Chat em Rust"
git remote add origin https://github.com/SEU-USUARIO/orbit-chat.git
git push -u origin main
```

Troque `SEU-USUARIO` pelo usuário ou organização que criou o repositório. Se já tiver o repositório local com o primeiro commit, execute apenas os dois últimos comandos.
