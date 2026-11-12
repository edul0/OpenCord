# Viscall

Chat online da Vistall, baseado no Orbit Chat. Esta primeira versão é para um grupo de confiança. Quem possui a chave de acesso entra no ambiente. O proprietário de um servidor novo pode restringir canais por cargo.

- Canais de texto e voz separados, com categorias, cargos por servidor e acesso por cargo a canais restritos.
- Perfis com nome, bio, foto e banner. O lápis sobre o banner abre as opções de cor, imagem ou GIF animado (até 1 MB e 1600 × 900). Clique no nome de uma pessoa em uma mensagem para abrir o perfil.
- Mensagens gravadas no servidor, com atualização do histórico a cada 1,8 segundo enquanto a página está visível.
- Chamadas WebRTC de até 10 pessoas por canal, com microfone, câmera e compartilhamento de tela. Um clique no canal de voz entra na chamada com um sinal sonoro, mesmo com a sala vazia. O painel mostra nomes e fotos dos participantes. A chamada continua enquanto você navega pelo chat. Câmera e tela podem ser transmitidas ao mesmo tempo. Cada tela compartilhada aparece separadamente, com controle de tela cheia. A mídia começa desligada.
- Aplicativo web instalável (PWA), pacote Windows e roteiro para APK Android.

## Rodar localmente

Com Rust 1.89 ou mais recente:

```sh
cargo run --locked
```

Abra `http://127.0.0.1:8787` em duas janelas. Envie uma mensagem, confirme que ela aparece na outra janela e reinicie o servidor para verificar o histórico. Para chamadas, clique em **conversa** na lista **Canais de voz** nas duas janelas. Use fones de ouvido para evitar eco. O compartilhamento fica disponível quando o navegador oferece captura de tela.

O arquivo padrão é `orbit.log`. Você pode informar um caminho como primeiro argumento ou definir `VISCALL_DATA`. O formato preserva o histórico existente do Orbit Chat. O servidor mantém uma única instância por arquivo e grava em disco antes de confirmar o envio.

```sh
cargo fmt --check
cargo test --locked
cargo build --locked
```

## Organizar um servidor

Abra **Meu perfil** no rodapé da lista de canais e salve seu nome. Crie um servidor pelo botão **+** da barra lateral. Na engrenagem do servidor, crie categorias e cargos, atribua cargos a perfis e escolha a categoria e o cargo necessário para acessar cada canal. O canal inicial permanece aberto para os participantes do piloto. O servidor de exemplo e os servidores antigos continuam disponíveis como espaços compartilhados. A configuração de cargos e categorias está disponível nos servidores novos, que têm um proprietário.

A identidade do perfil fica vinculada ao navegador em que foi criada. Esta versão ainda precisa de contas recuperáveis para usar o mesmo perfil em vários dispositivos. O guia REA orientou a abordagem e o comportamento observado foi comparado com a documentação pública. [Guia REA](https://github.com/inematds/rea-engenharia-reversa). [Canais de texto e voz](https://support.discord.com/hc/en-us/articles/4412085582359-Text-Channels-Text-Chat-In-Voice-Channels). [Perfis do Discord](https://support.discord.com/hc/en-us/articles/4403147417623-Custom-Profiles).

## Publicação e aplicativos

Veja [implantação, backups, TURN e empacotamento](deploy/README.md). O servidor precisa estar online para sincronizar mensagens e iniciar chamadas, inclusive nos aplicativos instalados.
