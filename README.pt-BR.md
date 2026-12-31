<!-- markdownlint-disable-file MD041 -->
<p align="center">
  <img src="docs/images/readme-banner.pt-BR.jpg" alt="3D New Era AI: projete a sua casa conversando com uma IA e veja tudo ganhar forma na tela. Gratuito e de código aberto para Windows, macOS, Linux e navegador.">
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9MT55M4M7B76"><img src="docs/images/badges/ms-pt.png" alt="Baixe na Microsoft Store" height="56"></a>
  &nbsp;
  <a href="https://snapcraft.io/newera"><img src="docs/images/badges/snap-pt.png" alt="Disponível na Snap Store" height="56"></a>
</p>

<p align="center">
  <a href="https://3dneweraai.com/app/"><b>Usar no navegador</b></a> · <a href="https://3dneweraai.com/">Site</a> · <a href="README.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/3dneweraai/3d-new-era-ai/releases/latest"><img src="https://img.shields.io/github/v/release/3dneweraai/3d-new-era-ai?style=flat-square&label=vers%C3%A3o" alt="Última versão"></a>
  <a href="#licença"><img src="https://img.shields.io/badge/licen%C3%A7a-MIT%20OU%20Apache--2.0-blue?style=flat-square" alt="Licença: MIT OU Apache-2.0"></a>
  <a href="https://github.com/3dneweraai/3d-new-era-ai/discussions"><img src="https://img.shields.io/badge/conversa-Discussions-8957e5?style=flat-square&logo=github" alt="GitHub Discussions"></a>
  <a href="https://github.com/sponsors/leandrodaf"><img src="https://img.shields.io/badge/apoie-GitHub%20Sponsors-ea4aaa?style=flat-square&logo=githubsponsors&logoColor=white" alt="Apoie no GitHub"></a>
</p>

![O editor com um apartamento de 105 m² mobiliado: catálogo, planta humanizada e vista 3D ao vivo](docs/images/editor.png)

## É só pedir

Abra o editor, conecte a IA que você já usa (Claude, ChatGPT, Gemini, Cursor, Codex ou
qualquer outra) e diga o que quer:

> *"Desenhe um quarto de 4 × 5 m com porta e janela, mobilie e gere uma foto."*

A IA levanta as paredes, coloca os móveis, monta os armários, confere a iluminação e o
espaço para circular e gera a imagem. Cada mudança aparece na sua tela na hora em que
acontece, e qualquer uma volta com Ctrl+Z. Você pode continuar desenhando à mão ao mesmo
tempo: você e a IA editam o mesmo projeto.

Sem conta, sem anúncios, sem marca d'água. Fala português, inglês, espanhol, francês,
alemão, ucraniano, russo e chinês.

## Feito com ele

Um apartamento real de 105 m², redesenhado a partir de uma planta e depois mobiliado,
iluminado e fotografado por um agente de IA. Todas as imagens abaixo saíram do editor.
**[Veja como foi feito →](docs/SHOWCASE.md)** (em inglês)

| | |
|---|---|
| ![Sala com painel ripado da TV](docs/images/showcase/01-living-window.jpg) | ![Mesa de jantar sob o pendente ao anoitecer](docs/images/showcase/09-dining-night.jpg) |
| ![Cozinha em L com piso de granilite](docs/images/showcase/04-kitchen.jpg) | ![Vista aérea em corte do apartamento](docs/images/showcase/12-aerial.jpg) |
| ![Painel ripado com a TV embutida](docs/images/showcase/03-tv-wall.jpg) | ![Suíte do casal à noite](docs/images/showcase/11-master-bedroom-night.jpg) |

## O que dá para fazer

- 🏠 **Desenhar uma casa do zero, ou a partir da foto de uma planta.** Paredes, cômodos,
  portas, janelas, escadas, telhados e vários pavimentos. Coloque uma planta escaneada e
  ele acha as paredes para você. Projetos do Sweet Home 3D abrem como estão.
- 🛋️ **Mobiliar no tamanho real.** Uma cama de 158 × 208 cm tem exatamente isso na planta
  e no 3D, então o que cabe na tela cabe no cômodo.
- 🪚 **Projetar móveis planejados.** Cozinhas, guarda-roupas, painéis de TV e bancadas,
  com a lista de corte que a marcenaria precisa para fabricar.
- 📸 **Gerar imagens que impressionam.** Fotos realistas com o sol e as luzes que você
  colocou, planta humanizada, cortes, elevações e vídeos de passeio.
- ✅ **Conferir se funciona para quem vai morar.** Espaço para circular, cozinha,
  acessibilidade para cadeira de rodas e a luz de cada cômodo, medidos pelas normas reais
  (como a NBR ISO/CIE 8995-1), cada problema com a correção pronta para aplicar.
- 🧾 **Saber o que comprar.** Tinta, piso e azulejo, papel de parede, rodapé, cortinas,
  tijolos e concreto, calculados cômodo a cômodo numa só lista de compras.
- 🔌 **Projetar a elétrica e a hidráulica** sobre a mesma planta, pela NBR 5410, NBR 5626 e
  NBR 8160.
- 🔀 **Testar ideias sem medo.** Copie a planta numa aba nova, mude, compare versões lado
  a lado e volte a qualquer ponto salvo.
- 🧩 **Trabalhar junto e estender.** Várias pessoas no mesmo projeto, cada uma com seu
  cursor, e plugins em qualquer linguagem pela API HTTP.
- 📤 **Levar para qualquer lugar.** PDF, SVG, PNG, DXF para o CAD, GLB e OBJ para outros
  programas 3D.

## Comece agora

Três jeitos de usar, todos gratuitos:

| | O que você tem | Conta |
|---|---|---|
| **[App para computador](#instalar)** | O editor completo no seu computador. Nada sai da sua máquina. | não precisa |
| **[No navegador](https://3dneweraai.com/app/)** | O mesmo editor numa aba, sem instalar nada. | não precisa |
| **[Na conversa com a sua IA](https://3dneweraai.com/connector/)** | Adicione `https://mcp.3dneweraai.com/mcp` no Claude ou no ChatGPT e projete direto pela conversa. | entrar com e-mail |

### Instalar

**Windows:** baixe na [Microsoft Store](https://apps.microsoft.com/detail/9MT55M4M7B76) ou
rode no PowerShell:

```powershell
irm https://raw.githubusercontent.com/3dneweraai/3d-new-era-ai/main/scripts/install-windows.ps1 | iex
```

**macOS** (Apple Silicon e Intel): rode no Terminal,

```sh
curl -fsSL https://raw.githubusercontent.com/3dneweraai/3d-new-era-ai/main/scripts/install-macos.sh | bash
```

ou use o Homebrew: `brew install --cask leandrodaf/tap/3d-new-era-ai`.

**Linux:** baixe na [Snap Store](https://snapcraft.io/newera) (ele também aparece na
Central de Aplicativos do Ubuntu) ou, no terminal:

```sh
sudo snap install newera
```

Os instaladores não pedem senha de administrador (menos o `snap`), põem o app no menu, o
`newera` no `PATH` e conectam ao Claude Code e ao Codex se você os tiver. Rodar o mesmo
comando de novo atualiza. Para desinstalar, use `install-macos.sh --uninstall`,
*Configurações → Aplicativos* no Windows ou `sudo snap remove newera`.

<details>
<summary>Prefere baixar o arquivo?</summary>

| [Windows (x64)](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-windows-x64.zip) | [macOS Apple Silicon](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-macos-apple-silicon.zip) | [macOS Intel](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-macos-intel.zip) | [Linux (x64)](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-linux-x64.tar.gz) |
|:---:|:---:|:---:|:---:|

Os programas não são assinados com certificado pago da Apple ou da Microsoft, então o
sistema pergunta uma vez:

- **Windows:** descompacte e abra o `newera-gui.exe`; se aparecer o SmartScreen, clique em
  *Mais informações* → *Executar assim mesmo*.
- **macOS:** descompacte e mova o *3D New Era AI* para Aplicativos, depois clique com o
  botão direito → *Abrir* → *Abrir*. No macOS 15 ou mais novo, tente abrir uma vez e vá em
  *Ajustes do Sistema* → *Privacidade e Segurança* → *Abrir Mesmo Assim*, ou rode
  `xattr -dr com.apple.quarantine "/Applications/3D New Era AI.app"`.
- **Linux:** `tar xzf newera-linux-x64.tar.gz && ./newera/newera`. Rode
  `./newera/install-desktop.sh` para pôr o app no menu, com ícone, e dar aos arquivos
  `.newera` ícone e duplo clique (`--uninstall` desfaz). Pede glibc 2.35 ou mais nova:
  Ubuntu 22.04, Debian 12, Fedora 36 ou qualquer versão posterior.

Os instaladores de uma linha e as lojas evitam esses avisos.
</details>

<details>
<summary>Se a janela não abrir</summary>

O editor desenha com a placa de vídeo. Quando um backend gráfico falha ao abrir, ele tenta
o próximo sozinho (Direct3D 12, Vulkan e OpenGL no Windows; OpenGL e depois OpenGL pelo X11
no Linux) e, se nenhum funcionar, avisa numa caixa de diálogo. Para escolher à mão:

- `WGPU_BACKEND=vulkan`, `dx12`, `metal` ou `gl` escolhe o backend.
- `WGPU_DX12_COMPILER=dxc` usa um `dxcompiler.dll` seu no lugar do compilador FXC embutido.
- No Linux sem driver de vídeo, o renderizador por software do Mesa desenha a janela:
  `LIBGL_ALWAYS_SOFTWARE=1 WGPU_BACKEND=gl newera`.

Numa máquina virtual sem suporte a GPU, use o [editor no navegador](https://3dneweraai.com/app/).
</details>

### Conecte sua IA

O editor tem um servidor [Model Context Protocol](https://modelcontextprotocol.io) embutido:
o padrão aberto que os apps de IA usam para trabalhar com outros programas. Enquanto o
editor está aberto, a sua IA o alcança em `http://127.0.0.1:7878/mcp`. O menu **IA** mostra
a configuração exata do seu cliente e pode registrá-lo para você.

Um clique, com o app instalado:

[![Install in Cursor](https://cursor.com/deeplink/mcp-install-dark.svg)](https://cursor.com/en/install-mcp?name=newera&config=eyJjb21tYW5kIjoibmV3ZXJhIiwiYXJncyI6WyJtY3AiXX0%3D)
[![Install in VS Code](https://img.shields.io/badge/VS_Code-Install_newera-0098FF?logo=visualstudiocode&logoColor=white)](https://insiders.vscode.dev/redirect/mcp/install?name=newera&config=%7B%22type%22%3A%22stdio%22%2C%22command%22%3A%22newera%22%2C%22args%22%3A%5B%22mcp%22%5D%7D)
[![Install in VS Code Insiders](https://img.shields.io/badge/VS_Code_Insiders-Install_newera-24bfa5?logo=visualstudiocode&logoColor=white)](https://insiders.vscode.dev/redirect/mcp/install?name=newera&config=%7B%22type%22%3A%22stdio%22%2C%22command%22%3A%22newera%22%2C%22args%22%3A%5B%22mcp%22%5D%7D&quality=insiders)

- **Claude ou ChatGPT, sem instalar nada:** adicione um conector personalizado com o
  endereço `https://mcp.3dneweraai.com/mcp` e entre com o seu e-mail
  ([passo a passo](https://3dneweraai.com/connector/)).
- **Claude Desktop:** baixe o `newera-mcp.mcpb` da
  [última versão](https://github.com/3dneweraai/3d-new-era-ai/releases/latest) e abra.
- **Claude Code:** `/plugin marketplace add 3dneweraai/3d-new-era-ai`, depois
  `/plugin install 3d-new-era-ai-desktop@3d-new-era-ai` (o app na sua tela) ou
  `/plugin install 3d-new-era-ai@3d-new-era-ai` (na nuvem).
- **Codex:** `codex plugin marketplace add 3dneweraai/3d-new-era-ai`.
- **Gemini CLI:** `gemini extensions install https://github.com/3dneweraai/3d-new-era-ai`.
- **No editor do navegador:** ligue o MCP no painel **IA** (Ctrl+Shift+M). A aba ganha um
  endereço que a sua IA alcança por um pequeno relay, porque uma aba não consegue abrir uma
  porta. O relay só repassa as mensagens e não guarda nada; o projeto fica na aba, e o
  endereço para de responder quando você desliga ou fecha a aba. Trate esse endereço como
  uma senha. Vídeo não é oferecido ali, porque travaria a aba por minutos.

<details>
<summary>Configuração manual de cada cliente</summary>

**Claude Code** (dentro de um clone deste repositório, o `.mcp.json` já configura)

```sh
claude mcp add --transport http newera http://127.0.0.1:7878/mcp
```

**Codex CLI**

```sh
codex mcp add newera --url http://127.0.0.1:7878/mcp
```

**Gemini CLI**

```sh
gemini mcp add --transport http newera http://127.0.0.1:7878/mcp
```

**VS Code (modo agente do Copilot)**

```sh
code --add-mcp '{"name":"newera","type":"http","url":"http://127.0.0.1:7878/mcp"}'
```

**Cursor** — `~/.cursor/mcp.json`

```json
{ "mcpServers": { "newera": { "url": "http://127.0.0.1:7878/mcp" } } }
```

**Windsurf** — `~/.codeium/windsurf/mcp_config.json`

```json
{ "mcpServers": { "newera": { "serverUrl": "http://127.0.0.1:7878/mcp" } } }
```

**Claude Desktop sem o pacote** — *Configurações → Desenvolvedor → Editar configuração*
(precisa do [Node.js](https://nodejs.org) para a ponte `mcp-remote`)

```json
{ "mcpServers": { "newera": { "command": "npx", "args": ["-y", "mcp-remote", "http://127.0.0.1:7878/mcp"] } } }
```

**DeepSeek, Qwen, Llama e outros modelos** — o que importa não é o modelo, e sim o app em
que você conversa. Use um que suporte MCP: [Cline](https://cline.bot) ou
[Roo Code](https://roocode.com) no VS Code, [Cherry Studio](https://cherry-ai.com),
[LM Studio](https://lmstudio.ai) ou [opencode](https://opencode.ai) (`opencode.json`):

```json
{ "mcp": { "newera": { "type": "remote", "url": "http://127.0.0.1:7878/mcp" } } }
```

**Qualquer outro cliente** — HTTP (Streamable) em `http://127.0.0.1:7878/mcp` ou, para
clientes que só iniciam um processo, stdio:

```json
{ "mcpServers": { "newera": { "command": "newera", "args": ["mcp"] } } }
```

Pelo stdio, com o editor aberto o agente edita a planta dessa janela; sem janela (ou com
`newera mcp --standalone`) ele trabalha num projeto próprio.
</details>

### O assistente embutido

Não usa nenhum app de IA? O editor tem um assistente próprio, no painel que abre junto com
ele (a varinha na barra de ferramentas abre e fecha). Peça em palavras e ele desenha,
mobilia e gera imagens no projeto aberto, e cada pedido se desfaz com um Ctrl+Z.

- **Com créditos (padrão).** Entre com a sua conta do 3D New Era: contas novas ganham 20
  fotos grátis na nuvem. O assistente funciona com créditos pré-pagos, do Pro (US$ 15 por
  mês ou US$ 150 por ano) ou de pacotes avulsos (1.000 créditos por US$ 10, 2.100 por
  US$ 20), comprados pelo Buy Me a Coffee. Vai pagar com outro e-mail? Cole o código da sua
  conta (`NE-…`, que aparece no painel) na nota do pagamento.
- **De graça, com a sua própria chave ou um modelo local.** Em *Editar → Preferências →
  Avançado: usar sua própria chave*, escolha Anthropic, OpenAI, OpenRouter, TrustedRouter ou, no
  app desktop, AI API (aiapi.network), cole a sua chave de API e clique em *Pronto* para
  guardá-la (a chave vai direto ao provedor e é cobrada por ele), ou escolha o Ollama e rode
  um modelo no seu computador sem pagar nada. A chave fica no chaveiro do sistema. Onde não
  há chaveiro (um Linux sem sessão gráfica, por exemplo), ela vai para um arquivo que só você
  lê, `assistant/<provedor>.key`, na pasta de configurações do app
  (`$XDG_CONFIG_HOME/3d-new-era-ai` quando essa variável existe; senão `~/.config/3d-new-era-ai`
  no Linux, `~/Library/Application Support/3d-new-era-ai` no macOS,
  `%APPDATA%\3d-new-era-ai` no Windows); *Esquecer a chave* apaga esse arquivo. No
  navegador, ela fica no armazenamento da página.

## Participe

O 3D New Era AI é feito às claras por gente que gosta de casas boas e de boas
ferramentas, e tem lugar para você, programando ou não.

- 🐛 **Achou algo estranho?** [Abra uma issue](https://github.com/3dneweraai/3d-new-era-ai/issues/new/choose).
  Uma captura de tela e os passos para chegar lá valem ouro.
- 💬 **Tem uma ideia ou uma dúvida?** Traga para as
  [Discussions](https://github.com/3dneweraai/3d-new-era-ai/discussions). Pode escrever
  em português.
- 🌍 **Fala outro idioma?** O editor é traduzido por quem usa: alemão, ucraniano e russo
  vieram da comunidade.
- 📐 **Conhece as normas de construção do seu país?** As revisões conferem os cômodos
  pelas normas reais, e o [JURISDICTIONS.md](docs/JURISDICTIONS.md) mostra como
  acrescentar as de um país.
- 🖼️ **Fez algo bonito com ele?** Compartilhe as imagens nas Discussions; as melhores
  podem entrar na vitrine.
- 🦀 **Quer programar?** Comece por uma issue marcada com
  [good first issue](https://github.com/3dneweraai/3d-new-era-ai/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)
  ou [help wanted](https://github.com/3dneweraai/3d-new-era-ai/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22)
  e leia o [CONTRIBUTING.md](CONTRIBUTING.md) (em inglês).

Para rodar, são três comandos, com Rust 1.95 ou mais novo ([rustup](https://rustup.rs)).
No Linux, também
`libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev`.

```sh
git clone https://github.com/3dneweraai/3d-new-era-ai
cd 3d-new-era-ai
make run          # o editor com uma casa de exemplo
```

`make release` gera o binário otimizado em `target/release/newera`, `make web-serve` serve
o editor do navegador em <http://127.0.0.1:8790>, `make check` roda as mesmas verificações
do CI, e `make` lista todos os comandos. O [guia de arquitetura](docs/ARCHITECTURE.md)
(em inglês) explica como as peças se encaixam.

### Obrigado

O 3D New Era AI é melhor porque estas pessoas dedicaram seu tempo a ele:

- [Eugene Vereshchagin](https://github.com/eugene-vereshchagin) — quantitativos (papel de
  parede, forro tensionado, revestimentos, rodapés, guarnições, cortinas, pintura, contrapiso e
  concreto, alvenaria), escadas paramétricas, telhados gerados a partir das paredes, exportação
  DXF, impressão, salvamento automático, lista de móveis, plano de corte nas chapas da
  marcenaria, biblioteca de modelos e o editor em russo.
- [Rafael Franco](https://github.com/rfoel) — eixos na vista 3D, paredes rebaixadas para mostrar
  os cômodos e correções na barra de ferramentas.
- [Illia Kusik](https://github.com/IKQR) — o editor em ucraniano.
- [Mcgee1704](https://github.com/Mcgee1704) — o editor em alemão.
- [Winston](https://github.com/vingchung) — aceleração Metal opcional para fotos e vídeos.
- [Kadon Dev](https://github.com/kadon-dev) — o painel lateral de controle de câmera e as ideias
  por trás dele.
- [Emile Silvis](https://github.com/emilesilvis) — abas de versão que não cobrem mais os
  controles da planta.

E a todo mundo que abre uma issue, testa uma versão ou indica o projeto: obrigado também.

## Apoie o projeto

Tudo aqui é gratuito e continua gratuito. A única coisa paga é o
[assistente embutido](#o-assistente-embutido) com os créditos do projeto, e ele também
funciona de graça com a sua própria chave ou um modelo local. O apoio não libera nada a
mais: ele paga o servidor, os certificados de assinatura de código e as taxas das lojas, e
compra o tempo que vira funcionalidade nova.

- **[Apoie no GitHub](https://github.com/sponsors/leandrodaf)**, por mês a partir de
  **US$ 1**, ou uma vez só. Quem apoia a partir de US$ 15 por mês tem o nome neste README,
  a partir de US$ 50 por mês tem prioridade nos pedidos de funcionalidade, e empresas a partir
  de US$ 200 por mês têm o logo aqui e no site.
- **[Me paga um café](https://buymeacoffee.com/leandrodaf)** com uma doação única, sem
  precisar de conta no GitHub.

Uma ⭐ no repositório e uma indicação para um amigo ajudam do mesmo jeito. Veja
[apoiar](https://3dneweraai.com/pricing/).

### Apoiadores

Obrigado a todo mundo que mantém o 3D New Era AI gratuito. Seu nome ou logo pode ser o
primeiro aqui: [seja um apoiador](https://github.com/sponsors/leandrodaf).

## Por dentro

Para quem desenvolve e para os curiosos. A lista completa de ferramentas MCP, os modos de
linha de comando e a organização do código estão no [README em inglês](README.md#under-the-hood).

<details>
<summary>Privacidade e telemetria: os relatórios de erro vêm ligados, e um clique desliga</summary>

O app envia relatórios de erro pelo Sentry, junto com as notas que os agentes deixam pela
ferramenta `feedback` do MCP: panics e minidumps de quedas do próprio processo (um driver de
vídeo que derruba o app), com as linhas de log antes deles; uma sessão por execução, para medir
quantas execuções de cada versão terminam sem queda; os logs do app; e quanto tempo levou cada
ferramenta MCP, só pelo nome. Vem **ligada por padrão** e desliga com um clique em
**Ajuda → Enviar relatórios de erro** (também em **Editar → Preferências…**) ou com `newera telemetry off`. Nada do projeto é
enviado — exceto o que a memória das pilhas de um minidump guardar no instante de uma queda
nativa, e o que um agente escrever numa nota de `feedback` (o objetivo, a chamada com seus
argumentos e a resposta, que podem citar cômodos e outros detalhes da planta) —, nem o IP nem
o nome da máquina; as linhas de log podem citar nomes de arquivo, com a
pasta pessoal trocada por `~`, e o token do MCP sai de todo relatório (menos da memória de um minidump, que vai como estava). O site e o editor no
navegador enviam seus erros, tempos de carregamento e gravações de sessão do mesmo jeito,
incluindo a área de desenho do editor, com os campos de formulário mascarados (veja a [política de privacidade](https://3dneweraai.com/privacy/)). Pela mesma chave, abrir o app conta um `app_open` —
id sorteado da instalação, versão, sistema, arquitetura e modo —, o pedido de apoio conta um
`support_prompt` quando aparece e qual botão o fechou, e os instaladores contam uma
instalação e uma desinstalação, dizendo o sistema e se o app veio de uma versão publicada ou
foi compilado ali. As duas contagens vão para `3dneweraai.com/ping`, um endereço do site que
guarda o segredo do Google Analytics e repassa a contagem sem levar o IP adiante: vai só o
país. Pela mesma chave, o app manda ao Sentry **métricas de uso** — números com poucos rótulos
fixos, sem id de instalação: quantas vezes cada ferramenta é chamada (pelo MCP ou pelo
assistente), quanto levou e como terminou, quais itens de menu são escolhidos (pelo rótulo em
português) e, de cada sessão do assistente, como terminou e quantos passos, tokens e dólares
custou — e um **rastro de cada pedido ao assistente** para o monitoramento de agentes de IA do
Sentry: um trecho por chamada ao modelo, com o modelo, os tokens e o custo estimado, e um por
ferramenta executada, só pelo nome. Nunca o pedido, as palavras do modelo, o prompt de sistema
nem o que as ferramentas receberam e responderam; um nome de modelo digitado por você vai como `custom`, e um nome de ferramenta inventado pelo modelo, como `unknown`. Uma execução manda no máximo 20.000 métricas,
e um quarto das chamadas de ferramenta do MCP vira rastro (todas são contadas). Um build feito sem as chaves do projeto conta pelo mesmo endereço, então instalar
compilando conta como qualquer outra instalação; `cargo build` num clone e a integração
contínua não contam nada. O conector na nuvem guarda só o necessário: e-mail, projetos e uso,
nunca a conversa. Veja a [política de privacidade](https://3dneweraai.com/privacy/).

Fora dessa chave, o app desktop pergunta à API pública do GitHub qual é a última versão ao abrir,
sem enviar nada sobre a instalação, e avisa na barra de status quando há uma mais nova.
</details>

**Para ler mais (em inglês):** [arquitetura](docs/ARCHITECTURE.md) ·
[normas e fontes](docs/STANDARDS.md) · [vitrine](docs/SHOWCASE.md) ·
[distribuição](docs/DISTRIBUTION.md) · [roadmap](docs/ROADMAP.md) ·
[changelog](CHANGELOG.md)

## Licença

Licenciado sob a [Apache License 2.0](LICENSE-APACHE) ou a [licença MIT](LICENSE-MIT), à
sua escolha.
