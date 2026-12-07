# 3D New Era AI

[English](README.md) · **Português (Brasil)** · **[Site](https://3dneweraai.com/)** · **[Usar no navegador](https://3dneweraai.com/app/)**

[![CI](https://github.com/3dneweraai/3d-new-era-ai/actions/workflows/ci.yml/badge.svg)](https://github.com/3dneweraai/3d-new-era-ai/actions/workflows/ci.yml)
[![Última versão](https://img.shields.io/github/v/release/3dneweraai/3d-new-era-ai?label=vers%C3%A3o)](https://github.com/3dneweraai/3d-new-era-ai/releases/latest)
[![Licença: MIT OU Apache-2.0](https://img.shields.io/badge/licen%C3%A7a-MIT%20OU%20Apache--2.0-blue.svg)](#licença)
[![Apoie no GitHub](https://img.shields.io/badge/apoie-GitHub%20Sponsors-ea4aaa?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/leandrodaf)
[![Buy Me a Coffee](https://img.shields.io/badge/doe-Buy%20Me%20a%20Coffee-ffdd00?logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/leandrodaf)

Um editor de **projetos de casa, planta baixa e interiores** de código aberto, feito em
Rust para que **a sua IA projete junto com você**. Ele vem com um servidor
[Model Context Protocol](https://modelcontextprotocol.io): o Claude, o ChatGPT, o Codex, o
Gemini, o Cursor ou qualquer outro cliente MCP desenha as paredes, mobilia os cômodos,
projeta a marcenaria, confere iluminação e ergonomia pelas normas e renderiza as fotos,
com cada alteração aparecendo na tela na hora e a um Ctrl+Z de distância.

Uma alternativa ao Sweet Home 3D para Windows, macOS, Linux e navegador, em português,
inglês, espanhol, francês, ucraniano e russo.

![Editor com um apartamento de 105 m² mobiliado: catálogo, planta humanizada e vista 3D ao vivo](docs/images/editor.png)

## Três jeitos de usar

| | O que você tem | Conta |
|---|---|---|
| **[App para computador](#instalar)** | O editor completo na sua máquina, com um servidor MCP local em `127.0.0.1:7878`. Nada sai do seu computador. | não precisa |
| **[Editor no navegador](https://3dneweraai.com/app/)** | O mesmo editor numa aba (WebGPU ou WebGL). Ligue o MCP dele e a sua IA edita o projeto da aba. | não precisa |
| **[Conector na nuvem](https://3dneweraai.com/connector/)** | Adicione `https://mcp.3dneweraai.com/mcp` no Claude ou no ChatGPT e projete pela conversa, com os projetos guardados na sua conta. | entrar com e-mail |

O app e o editor no navegador são gratuitos, de código aberto e não pedem conta. O
conector na nuvem também é gratuito, sem limites.

## Instalar

**Windows** — no PowerShell:

```powershell
irm https://raw.githubusercontent.com/3dneweraai/3d-new-era-ai/main/scripts/install-windows.ps1 | iex
```

**macOS** (Apple Silicon e Intel) — no Terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/3dneweraai/3d-new-era-ai/main/scripts/install-macos.sh | bash
```

ou com o Homebrew: `brew install --cask leandrodaf/tap/3d-new-era-ai`.

Os instaladores valem só para o seu usuário, sem senha de administrador: o app aparece no
Menu Iniciar ou no Launchpad, o `newera` entra no `PATH`, o servidor MCP é registrado no
Claude Code e no Codex se você os tiver, e o mesmo comando atualiza. Para desinstalar, use
`install-macos.sh --uninstall` ou *Configurações → Aplicativos* no Windows.

No Windows, ele também está na Microsoft Store:

[![Baixe na Microsoft Store](https://3dneweraai.com/microsoft-store.svg)](https://apps.microsoft.com/detail/9MT55M4M7B76)

Prefere baixar o arquivo?

| [Windows (x64)](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-windows-x64.zip) | [macOS Apple Silicon](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-macos-apple-silicon.zip) | [macOS Intel](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-macos-intel.zip) | [Linux (x64)](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-linux-x64.tar.gz) |
|:---:|:---:|:---:|:---:|

<details>
<summary>Primeira abertura de um arquivo baixado</summary>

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

Os instaladores de uma linha evitam esses avisos.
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

## Conecte sua IA

**Na nuvem, sem instalar nada.** No Claude ou no ChatGPT, adicione um conector
personalizado com o endereço `https://mcp.3dneweraai.com/mcp` e entre com o seu e-mail.
Passo a passo: <https://3dneweraai.com/connector/>.

**Com o app.** Enquanto o editor está aberto, ele serve o MCP em
`http://127.0.0.1:7878/mcp` (ou rode `newera serve` para ficar sem janela). O menu **IA**,
ou o indicador de MCP na barra de status, mostra a configuração do seu cliente, pode
registrá-lo para você e lista as ferramentas que o agente chama, na hora em que chama.

**Numa aba do navegador.** Abra <https://3dneweraai.com/app/> e ligue o MCP no painel
**IA** (Ctrl+Shift+M). A aba ganha um endereço que a sua IA alcança por um pequeno relay,
porque uma aba não consegue abrir uma porta. O relay só repassa as mensagens e não guarda
nada; o projeto fica na aba, e o endereço para de responder quando você desliga ou fecha a
aba. Trate esse endereço como uma senha. Vídeo não é oferecido ali, porque travaria a aba
por minutos.

Depois é só pedir, por exemplo: *"Desenhe um quarto de 4 × 5 m com porta e janela,
mobilie e gere uma foto."*

### O assistente embutido

O editor também tem um assistente próprio, no painel que abre junto com ele (a varinha na
barra de ferramentas abre e fecha): peça em palavras e ele desenha, mobilia e gera imagens
no projeto aberto, e cada pedido se desfaz com um Ctrl+Z. Ele usa as mesmas ferramentas do
servidor MCP.

- **Com créditos (padrão).** Entre com a sua conta do 3D New Era: contas novas ganham 20
  fotos grátis na nuvem. O assistente funciona com créditos pré-pagos, do Pro (US$ 15 por
  mês ou US$ 150 por ano) ou de pacotes avulsos (1.000 créditos por US$ 10, 2.100 por
  US$ 20), comprados pelo Buy Me a Coffee. Vai pagar com outro e-mail? Cole o código da sua
  conta (`NE-…`, que aparece no painel) na nota do pagamento.
- **De graça, com a sua própria chave ou um modelo local.** Em *Editar → Preferências →
  Avançado: usar sua própria chave*, escolha Anthropic, OpenAI ou OpenRouter e cole a sua
  chave de API, que vai direto ao provedor e é cobrada por ele, ou escolha o Ollama e rode
  um modelo no seu computador sem pagar nada. A chave fica no chaveiro do sistema. Onde não
  há chaveiro (um Linux sem sessão gráfica, por exemplo), ela vai para um arquivo que só você
  lê, `assistant/<provedor>.key`, na pasta de configurações do app
  (`$XDG_CONFIG_HOME/3d-new-era-ai` quando essa variável existe; senão `~/.config/3d-new-era-ai`
  no Linux, `~/Library/Application Support/3d-new-era-ai` no macOS,
  `%APPDATA%\3d-new-era-ai` no Windows); *Esquecer a chave* apaga esse arquivo. No
  navegador, ela fica no armazenamento da página.

### Configurar o cliente

Um clique, com o app instalado:

[![Install in Cursor](https://cursor.com/deeplink/mcp-install-dark.svg)](https://cursor.com/en/install-mcp?name=newera&config=eyJjb21tYW5kIjoibmV3ZXJhIiwiYXJncyI6WyJtY3AiXX0%3D)
[![Install in VS Code](https://img.shields.io/badge/VS_Code-Install_newera-0098FF?logo=visualstudiocode&logoColor=white)](https://insiders.vscode.dev/redirect/mcp/install?name=newera&config=%7B%22type%22%3A%22stdio%22%2C%22command%22%3A%22newera%22%2C%22args%22%3A%5B%22mcp%22%5D%7D)
[![Install in VS Code Insiders](https://img.shields.io/badge/VS_Code_Insiders-Install_newera-24bfa5?logo=visualstudiocode&logoColor=white)](https://insiders.vscode.dev/redirect/mcp/install?name=newera&config=%7B%22type%22%3A%22stdio%22%2C%22command%22%3A%22newera%22%2C%22args%22%3A%5B%22mcp%22%5D%7D&quality=insiders)

**Claude Desktop:** baixe o `newera-mcp.mcpb` da
[última versão](https://github.com/3dneweraai/3d-new-era-ai/releases/latest) e abra.

**Plugins com skills:**

| Cliente | Comando |
|---|---|
| Claude Code | `/plugin marketplace add 3dneweraai/3d-new-era-ai`, depois `/plugin install 3d-new-era-ai-desktop@3d-new-era-ai` (o app na sua tela) ou `/plugin install 3d-new-era-ai@3d-new-era-ai` (na nuvem) |
| Codex | `codex plugin marketplace add 3dneweraai/3d-new-era-ai` |
| Gemini CLI | `gemini extensions install https://github.com/3dneweraai/3d-new-era-ai` |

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

## Vitrine

Um apartamento real de 105 m², redesenhado a partir de uma planta com licença aberta,
mobiliado, iluminado e fotografado por um agente de IA só pelo MCP: paredes tiradas da
imagem, portas abrindo para o lado certo, painel ripado da TV, cozinha em L e armários
feitos com `cabinet_run`, spots dimensionados por fotometria pela NBR ISO/CIE 8995-1 e
fotos com path tracing. Todas as imagens saíram do próprio editor.
**[Veja como foi feito →](docs/SHOWCASE.md)** (em inglês)

| Planta humanizada com os acabamentos reais | Vista aérea em corte |
|---|---|
| ![Planta humanizada com acabamentos reais](docs/images/showcase/13-rendered-plan.jpg) | ![Vista aérea em corte do apartamento](docs/images/showcase/12-aerial.jpg) |

| De dia | Ao anoitecer, luzes acesas |
|---|---|
| ![Sala com painel ripado da TV](docs/images/showcase/01-living-window.jpg) | ![Mesa de jantar sob o pendente ao anoitecer](docs/images/showcase/09-dining-night.jpg) |
| ![Jantar e estar olhando para a janela](docs/images/showcase/02-dining-living.jpg) | ![Cozinha em L à noite](docs/images/showcase/10-kitchen-night.jpg) |
| ![Cozinha em L com piso de granilite](docs/images/showcase/04-kitchen.jpg) | ![Suíte do casal à noite](docs/images/showcase/11-master-bedroom-night.jpg) |

## O que ele faz

- **Planta a partir de qualquer coisa.** Desenhe paredes retas, curvas e inclinadas, ou
  coloque uma planta escaneada em escala real e deixe o `trace_background` achar as
  paredes. Abre projetos do Sweet Home 3D (`.sh3d`) como estão.
- **Marcenaria que a oficina consegue fazer.** Armários, guarda-roupas, painéis ripados,
  bancadas com recortes exatos de cuba e cooktop, sancas com LED e sofás modulares, com
  lista de corte em CSV ou DXF/SVG.
- **O que comprar, num lugar só.** `quantities` (e *Planta → Quantitativos…*, uma janela
  para todas as contas: papel de parede, lista de corte da marcenaria, pontos de elétrica e
  hidráulica) calcula os rolos de papel de parede de cada cômodo: faixas na altura de cada
  parede, pedaços acima de portas e janelas tirados das sobras, encaixe da estampa (reto ou
  desencontrado), nada atrás da marcenaria, e o plano de corte rolo a rolo em CSV; e o teto
  tensionado: panos de filme numa direção por cômodo, a que pede menos panos, barras de
  perfil, cantos, uma plataforma para cada luminária e a altura final do teto; e pisos e
  azulejos: paginação reta,
  amarrada ou diagonal a partir do início que gasta menos, recortes das sobras, argamassa,
  rejunte, espaçadores e impermeabilização das áreas molhadas; e rodapé: barras em volta das
  paredes, parando nas guarnições das portas e nas peças fixas, contornando o requadro dos
  vãos sem porta, com as junções atrás dos móveis e os cantos, conectores e terminais do
  sistema de encaixe ou os cortes a 45° e a cola do colado; e guarnições e batentes: as
  guarnições de cada lado de cada porta e os aumentos de batente onde a parede é mais funda
  que o batente; e cortinas e persianas: o varão passando da janela (nunca da parede), o
  tecido da cortina e do voal pelo franzido e pela largura do tecido, fita franzidora,
  ganchos e a persiana na medida do vão; e pintura: paredes até o teto menos portas, janelas
  e marcenaria, os requadros das janelas, tetos na inclinação, demãos, fundo preparador e a
  combinação de latas que sobra menos; e contrapiso e concreto: o contrapiso dos cômodos em
  sacos de argamassa pronta ou cimento e areia, com lona e fita de borda, e o concreto das
  lajes de cada pavimento, dos pilares e das sapatas, com o traço na obra e a taxa usual de
  aço; e alvenaria: os tijolos ou blocos de cada parede pelo seu tipo, a argamassa e as
  vergas sobre os vãos. Uma aba de resumo junta a lista de compras de todas as contas, salva
  num só CSV.
- **Conferido para quem vai morar.** Revisão de ergonomia (circulação, camas e banheiros
  por pessoa, triângulo da cozinha, giro de cadeira de rodas) e lux por cômodo por
  fotometria, cada achado ligado à [norma de origem](docs/STANDARDS.md) e com a correção
  pronta para aplicar.
- **Projetos elétrico e hidráulico** sobre a mesma planta, pela NBR 5410, NBR 5626 e
  NBR 8160.
- **Imagens que vendem o projeto.** Planta humanizada, elevações e cortes, vista aérea em
  corte, fotos com o sol da bússola e as luzes que você colocou, e vídeos por um caminho de
  câmera. Tudo renderiza na CPU, até num servidor sem tela.
- **Os hábitos de editor do Sweet Home 3D.** Lista de móveis ordenável com exportação em
  CSV, impressão (planta, lista de móveis e vista 3D em A4, A3 ou Carta), agrupar e
  desagrupar, alinhar e distribuir, cor e imagem por material nos modelos importados e
  salvamento automático com recuperação após falha.
- **Telhados e estrutura.** Telhados de quatro, duas ou uma água gerados sobre as paredes,
  com claraboias e as paredes acompanhando; escadas reta, em L, em U e caracol a partir dos
  parâmetros; a planta sai também em DXF, por camadas, para o CAD.
- **Alternativas sem medo.** Duplique a planta numa aba nova, mude e compare lado a lado.

A lista completa de ferramentas MCP, os modos de linha de comando e como compilar estão no
[README em inglês](README.md).

## Privacidade e telemetria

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
país. Um build feito sem as chaves do projeto conta pelo mesmo endereço, então instalar
compilando conta como qualquer outra instalação; `cargo build` num clone e a integração
contínua não contam nada. O conector na nuvem guarda só o necessário: e-mail, projetos e uso,
nunca a conversa. Veja a [política de privacidade](https://3dneweraai.com/privacy/).

Fora dessa chave, o app desktop pergunta à API pública do GitHub qual é a última versão ao abrir,
sem enviar nada sobre a instalação, e avisa na barra de status quando há uma mais nova.

## Apoie o projeto

Tudo acima é gratuito, sem limites, e continua gratuito. A única coisa paga é o
[assistente embutido](#o-assistente-embutido) com os créditos do projeto, e ele também
funciona de graça com a sua própria chave ou um modelo local. O apoio não libera nada a
mais: todo mundo já tem tudo. Ele paga o servidor, os certificados de
assinatura de código e as taxas das lojas, e compra o tempo que vira funcionalidade nova. Se
o 3D New Era AI te poupa tempo, dá para ajudar de dois jeitos:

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

## Agradecimento especial

O 3D New Era AI é melhor porque estas pessoas dedicaram seu tempo a ele — código, traduções,
relatos de bugs e ideias. Muito obrigado:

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

## Contribuir

Contribuições são bem-vindas. O guia está em [CONTRIBUTING.md](CONTRIBUTING.md) (em
inglês); `make check` roda as mesmas verificações do CI.

## Licença

Licenciado sob a [Apache License 2.0](LICENSE-APACHE) ou a [licença MIT](LICENSE-MIT), à
sua escolha.
