# Implantação do Viscall

## Servidor e subdomínio

Use uma máquina Linux disponível 24 horas, com armazenamento persistente. Uma máquina já disponível pode evitar uma mensalidade adicional. O consumo de energia, o link, a disponibilidade e a manutenção dependem da sua infraestrutura.

1. Aponte o registro DNS `A` de `viscall.vistall.com.br` para o IP público do servidor. Adicione `AAAA` apenas se o IPv6 também alcançar o servidor. Permita TCP 80 e 443 até o Caddy. O Rust permanece acessível apenas pela interface local na configuração abaixo.
2. Compile com `cargo build --release --locked` e instale `target/release/orbit-chat` como `/usr/local/bin/viscall`.
3. Crie o usuário e grupo de sistema `viscall`. Instale `deploy/viscall.service` em `/etc/systemd/system/`. Em `/etc/viscall.env`, acessível apenas por root (modo 0600), configure `VISCALL_ACCESS_KEY` com o resultado de `openssl rand -hex 32`. Compartilhe a chave somente com o grupo. Alterá-la encerra a validade das sessões em novas requisições. Para encerrar também as chamadas abertas, reinicie o processo.
4. Execute `sudo systemctl daemon-reload` e `sudo systemctl enable --now viscall`. O diretório persistente será `/var/lib/viscall`. Para importar dados anteriores, pare o serviço, copie o `orbit.log` para esse diretório e ajuste o proprietário para `viscall:viscall` antes de iniciar.
5. Inclua o bloco de `deploy/Caddyfile` na configuração do Caddy e recarregue o serviço. Ele termina TLS e encaminha HTTP e WebSocket. Verifique HTTPS, login, chat em duas sessões e uma chamada entre Wi-Fi e rede móvel. Teste também um reinício com uma mensagem já confirmada. [Caddy e HTTPS automático](https://caddyserver.com/docs/automatic-https). [Proxy reverso do Caddy](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy).

O login usa uma chave compartilhada e uma sessão de sete dias. O login dá acesso ao piloto. O proprietário de um servidor novo pode restringir canais por cargo. O perfil e seus cargos dependem da identidade guardada no navegador. O armazenamento e a sinalização são de uma única instância. O histórico é mantido em memória e a visualização carrega o histórico inteiro do canal. Esse modelo atende ao piloto e limita o volume e o número de usuários que a instalação suporta.

## Persistência e backup

Mantenha `/var/lib/viscall` em disco persistente, inclusive se empacotar o servidor em contêiner. Agende cópias periódicas para outro dispositivo ou armazenamento e restrinja o acesso ao backup, que contém texto das mensagens. Para um backup consistente, pause o serviço com `sudo systemctl stop viscall`, copie `/var/lib/viscall/orbit.log` para um destino datado e execute `sudo systemctl start viscall`. Um snapshot consistente do volume também serve. Valide a restauração periodicamente em uma instância isolada. Para restaurar em produção, pare o serviço, preserve o arquivo atual, copie o backup e restaure proprietário `viscall:viscall` e modo 0600. A restauração recupera até o momento da cópia.

O plano gratuito do Render, por exemplo, usa disco efêmero e tem suspensão por inatividade e cotas. Gravar `orbit.log` nesse disco pode apagar o histórico ao reiniciar ou publicar. Esta versão precisa de um host com volume persistente. [Limites do Render Free](https://render.com/docs/free).

## WebRTC e TURN

As chamadas usam uma malha WebRTC com até 10 pessoas por canal. Cada participante envia uma cópia de sua mídia a cada um dos outros, até nove envios por pessoa. A qualidade em grupos grandes depende especialmente da banda de upload e da capacidade dos aparelhos. As conexões tentam usar o STUN configurado em `VISCALL_STUN_URL`. O padrão usa o STUN público do Google. Uma variável vazia desativa STUN. Algumas redes bloqueiam a conexão direta e precisam de um relay TURN.

Para habilitar coturn, configure `use-auth-secret`, `static-auth-secret` com uma chave aleatória própria, `realm`, IP público (e `external-ip` se houver NAT), portas de escuta e um intervalo de portas de relay. No firewall, libere os protocolos e portas configurados, tipicamente 3478 UDP/TCP, 5349 TCP para TURN/TLS e o intervalo UDP de relay. Em TURN/TLS, configure certificado válido para o nome do host. Configure cotas de alocação e banda no coturn e monitore uso. [Configuração oficial do coturn](https://github.com/coturn/coturn/blob/master/examples/etc/turnserver.conf).

Exemplo para `/etc/viscall.env`, após configurar o host e o DNS de TURN:

```ini
VISCALL_TURN_URLS=turn:turn.vistall.com.br:3478?transport=udp,turns:turn.vistall.com.br:5349?transport=tcp
VISCALL_TURN_SECRET=mesmo-valor-de-static-auth-secret-do-coturn
```

O endpoint autenticado `/ice` fornece credenciais de relay com validade de até 24 horas. Guarde o segredo apenas nos servidores. Confirme o relay em redes diferentes ou em teste configurando `iceTransportPolicy: "relay"` no cliente de teste e inspecionando o tipo de candidato em `chrome://webrtc-internals`. O coturn é software gratuito. O tráfego retransmitido consome banda do host e pode atingir cotas ou gerar cobrança. HTTPS, disco, tráfego e disponibilidade dependem do serviço contratado ou da infraestrutura própria.

## Aplicativos

**PWA** — Abra a versão HTTPS e use a opção de instalação do navegador no desktop ou Android. No iOS, use Safari → Compartilhar → Adicionar à Tela de Início. A opção de transmitir a tela depende da API de captura do navegador. Em aparelhos sem essa API, a transmissão pode ser recebida, mas a interface omite o botão de compartilhar. [Compatibilidade de captura de tela](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getDisplayMedia#browser_compatibility).

**Windows x64** — Em Windows com Node.js, rode `npm ci` e `npm run build:windows` dentro de `desktop/`. O executável portátil sai em `desktop/dist/` e abre a versão HTTPS de produção. No Electron, a transmissão pede confirmação para compartilhar a tela principal. O executável sai sem assinatura e o Windows pode exibir um aviso. [Electron Builder para Windows](https://www.electron.build/win.html).

**Android APK** — Depois de publicar a PWA, copie `deploy/twa-manifest.json` para um diretório de build separado. Instale o Bubblewrap com `npm install -g @bubblewrap/cli` e configure o JDK e o SDK Android solicitados pela ferramenta. Crie ou reutilize um keystore e ajuste `signingKey.path` e `signingKey.alias` na cópia. Rode `bubblewrap update --skipVersionUpgrade` nesse diretório para gerar o projeto, depois `bubblewrap build` para gerar o APK assinado. Instale em um aparelho de teste com `adb install app-release-signed.apk`. Guarde o keystore e suas senhas fora do repositório. [Trusted Web Activities](https://developer.android.com/develop/ui/views/layout/webapps/trusted-web-activities). [Bubblewrap CLI](https://github.com/GoogleChromeLabs/bubblewrap/blob/main/packages/cli/README.md).

Associe o APK ao domínio. Copie `deploy/assetlinks.example.json` para `/srv/viscall/.well-known/assetlinks.json` e substitua o marcador pela impressão SHA-256 do certificado que assina o APK (`keytool -list -v -keystore CAMINHO`). Dentro do bloco de site do Caddy, acrescente:

```caddyfile
handle /.well-known/assetlinks.json {
	root * /srv/viscall
	file_server
}
handle {
	reverse_proxy 127.0.0.1:8787
}
```

Esse trecho substitui a linha única de `reverse_proxy` do exemplo. Confirme HTTP 200 com JSON no endereço público e teste abertura em tela cheia no Android. [Digital Asset Links](https://developers.google.com/digital-asset-links/v1/getting-started).

A PWA dispensa publicação em loja. A distribuição nativa na App Store normalmente exige inscrição paga no Apple Developer Program. [Apple Developer Program](https://developer.apple.com/programs/whats-included/).
