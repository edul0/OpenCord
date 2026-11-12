# Viscall

Chat online da Vistall, baseado no Orbit Chat. Esta primeira versão é para um grupo de confiança. Quem possui a chave de acesso pode ver todos os servidores, canais e mensagens. O nome exibido é escolhido por cada participante.

- Mensagens gravadas no servidor, com atualização do histórico a cada 1,8 segundo enquanto a página está visível.
- Chamadas WebRTC de até 10 pessoas por canal, com microfone, câmera e compartilhamento de tela. Os participantes entram pelo mesmo canal. A tela substitui a câmera durante o compartilhamento. A mídia começa desligada.
- Aplicativo web instalável (PWA), pacote Windows e roteiro para APK Android.

## Rodar localmente

Com Rust 1.89 ou mais recente:

```sh
cargo run --locked
```

Abra `http://127.0.0.1:8787` em duas janelas. Envie uma mensagem, confirme que ela aparece na outra janela e reinicie o servidor para verificar o histórico. Para chamadas, clique em **Entrar na chamada** nas duas janelas do mesmo canal. Use fones de ouvido para evitar eco. O compartilhamento fica disponível quando o navegador oferece captura de tela.

O arquivo padrão é `orbit.log`. Você pode informar um caminho como primeiro argumento ou definir `VISCALL_DATA`. O formato preserva o histórico existente do Orbit Chat. O servidor mantém uma única instância por arquivo e grava em disco antes de confirmar o envio.

```sh
cargo fmt --check
cargo test --locked
cargo build --locked
```

## Publicação e aplicativos

Veja [implantação, backups, TURN e empacotamento](deploy/README.md). O servidor precisa estar online para sincronizar mensagens e iniciar chamadas, inclusive nos aplicativos instalados.
