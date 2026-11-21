# Starply — contexto do projeto

Este arquivo é a referência de estado do projeto. Atualize-o quando funcionalidades ou armazenamento mudarem. O arquivo `docs/CONTEXTO.md` aponta para este contexto para evitar manter duas cópias divergentes.

## Objetivo e tecnologias

Launcher de Minecraft Java Edition com interface inspirada em launchers modernos.

- Interface: Svelte 5, TypeScript e CSS próprio.
- Aplicativo desktop: Tauri 2.
- Backend: Rust.
- APIs externas: Modrinth, Mojang, Fabric e Discord Rich Presence.
- Identificador Tauri: `com.starply.launcher`.

## Estrutura

- `src/App.svelte`: estado, navegação, telas, modais e integração da interface com comandos Tauri e APIs.
- `src/app.css`: tema, layout, componentes e responsividade da interface.
- `src/main.ts`: monta o componente principal.
- `src/lib/Icon.svelte`: associa nomes de ícones aos SVGs em `public/icons/`.
- `public/icons/`, `public/fonts/`: ícones e fontes da interface.
- `src-tauri/src/`: backend Rust (detalhes abaixo).
- `src-tauri/capabilities/default.json`: permissões Tauri da janela principal.
- `src-tauri/tauri.conf.json`: identificação, janela, comandos de desenvolvimento/build e configuração do bundle.
- `src-tauri/icons/`: ícones de distribuição e plataformas.
- `docs/GUIA-INICIO.md`: guia inicial de desenvolvimento; sua lista de próximos passos está desatualizada em relação ao estado atual.
- `docs/design/`: referências visuais das telas.
- `package.json` / `package-lock.json`: scripts e dependências da interface.
- `src-tauri/Cargo.toml` / `Cargo.lock`: dependências Rust.
- `index.html`: documento que hospeda a aplicação.
- `CONTEXTO.md`: este estado do projeto.
- `FALAR POR AQUI.md`: arquivo de apoio atualmente vazio.
- `src-tauri/target/`, `src-tauri/gen/`, `node_modules/` e `dist/`: saídas/dependências geradas, ignoradas pelo Git; não são fonte do aplicativo.

### Módulos Rust

- `main.rs`: ponto de entrada do executável; chama `starply_lib::run()`.
- `lib.rs`: inicializa o Tauri, plugin opener, janela e bandeja do sistema; controla fechar para bandeja e Discord Rich Presence; registra os comandos disponíveis à interface.
- `paths.rs`: centraliza `data_root` via `app.path().app_data_dir()`, a normalização do nome da instância e a resolução de pastas compartilhadas ou isoladas.
- `accounts.rs`: valida e persiste contas offline, troca/remove a conta ativa e salva imagens importadas do Locker.
- `instances.rs`: lê e grava os metadados das instâncias em JSON, valida os registros e importa/mescla a chave antiga do `localStorage` na primeira abertura.
- `launch.rs`: localiza Java, baixa client JAR, bibliotecas e assets, resolve bibliotecas Maven do Fabric, combina o perfil com a versão-base, extrai natives, registra classpath/comando (sem token) antes do início e captura `stdout`/`stderr` em bytes com substituição de UTF-8 inválido.
- `modrinth.rs`: consulta versões e instala arquivos ou modpacks do Modrinth; valida URLs, limites de tamanho, caminhos extraídos e dependências do manifesto do modpack.
- `build.rs`: integra as etapas de build do Tauri.

## Onde ficam os dados

O caminho-base vem de `app_data_dir()` do Tauri e varia por sistema operacional e configuração do app. Não se deve fixar um caminho de usuário ou calcular a pasta por conta própria.

Dentro dessa raiz:

- `accounts.json`: contas offline e conta ativa.
- `instances.json`: metadados das instâncias.
- `instances/<nome-seguro>/`: arquivos de jogo isolados quando o modo de armazenamento está em `separate`; inclui natives extraídos. No modo `shared`, os arquivos de jogo ficam na raiz dos dados.
- `runtimes/`: reservado para runtimes Java; o launcher ainda não baixa Java.
- `assets/`, `libraries/`, `versions/`: assets baixados, bibliotecas e JARs do Minecraft.
- `logs/<nome-seguro>.log`: saída `stdout`/`stderr` de cada processo do jogo.
- `locker/skins/`, `locker/capes/` e `locker/looks/`: imagens importadas pelo comando do Locker, organizadas por nome.

Observações importantes:

- `runtimes/` é reservado e ainda não recebe uma instalação de Java. Os logs persistem em `logs/` e também são acompanhados em tempo real pela interface.
- As preferências ficam em `localStorage` (`starply-settings`), não em arquivo JSON. O inventário do Locker (`starply-outfits`), os looks salvos (`starply-saved-looks`) e os grupos (`starply-instance-groups`) também usam `localStorage`. Notificações e seleção atual de visuais são temporárias.
- O `localStorage` de instâncias (`starply-instances`) é lido somente para importação inicial e removido após confirmação do backend. Novos carregamentos e gravações usam `instances.json`.
- A migração anterior centralizou os caminhos, mas **não** copiou arquivos de jogo de `.minecraft`. Dados antigos nessa pasta continuam intactos e não são descobertos automaticamente.
- Instalações Modrinth e o comando de iniciar o jogo usam o mesmo caminho canônico: raiz dos dados no modo compartilhado e `instances/<nome-seguro>` no modo separado.

## Estado atual

### Pronto / funcional dentro do escopo atual

- Aplicação Tauri com janela customizada, controles de minimizar/maximizar/fechar e bandeja do sistema.
- Persistência de contas offline em `accounts.json`: criar, selecionar e remover; UUID compatível com o formato de jogador offline.
- Persistência de metadados das instâncias em `instances.json`, com importação inicial do `localStorage`; interface permite criar, renomear, remover, filtrar e ordenar instâncias.
- Pesquisa e detalhes de projetos Modrinth pela API pública, com categorias, filtros, versões, paginação e instalação de arquivos/modpacks; para modpacks, as dependências do manifesto são a fonte final de compatibilidade.
- Armazenamento de imagens importadas no diretório de dados do app; o Locker registra nome, etiquetas, favoritos e modelo (slim/classic) localmente.
- Lançamento de jogo offline com downloads de assets/bibliotecas, saída capturada, estado do processo, parada e visualização de logs atuais ou anteriores.
- Configuração por instância de memória e resolução; atalhos abrem as pastas de mods e resource packs.
- Seleção de instâncias por clique direito para criar grupos e botão de marcar notificações individuais como lidas.
- Servidores adicionados pelo jogador e lista inicial baseada nos servidores visitados pelo launcher.
- Preferências de interface, zoom, raio dos cantos, memória, comportamento ao fechar e sons da interface; várias dessas preferências ainda são persistidas no `localStorage`.
- Discord Rich Presence básico, quando o cliente Discord está aberto.
- Testes unitários Rust para UUID/validação de contas, validação de caminhos de modpack e mesclagem/validação dos metadados das instâncias.

### Parcial / protótipo

- **Inicialização do Minecraft:** vanilla e Fabric têm preparação de assets, bibliotecas e natives e ciclo de vida do processo. O jogo ainda depende de um Java instalado no sistema; autenticação e lançamento são offline.
- **Versões e loaders:** as opções de versão da interface são fixas; o manifesto é consultado durante a inicialização, mas não há uma tela/lista dinâmica de versões. A seleção de Forge/NeoForge na interface não corresponde a instalação de loader no backend; apenas Fabric tem tratamento específico.
- **Bootstrap do jogo:** Java não é baixado/gerenciado: o launcher procura `JAVA_HOME`, `PATH` e caminhos conhecidos do Windows. O suporte a natives acompanha o sistema atual, mas precisa de validação prática nas outras plataformas.
- **Modrinth:** instalação de conteúdo e extração de overrides do modpack estão implementadas, mas ainda não instalam automaticamente o runtime Java nem o loader requerido pelo manifesto.
- **Loaders:** somente Fabric recebe perfil específico. Forge/NeoForge/Quilt ainda não são instalados pelo backend; selecionar esses loaders não produz uma instância com o loader correspondente.
- **Instâncias:** criar/editar salva metadados; não descobre mundos automaticamente. O botão de configuração controla memória/resolução e abre pastas para gerenciamento manual de mods/resource packs.
- **Home:** servidores são adicionados manualmente e registrados nas instâncias; não há descoberta automática do histórico de servidores do Minecraft. Notícias continuam demonstrativas.
- **Locker:** as imagens importadas e metadados do inventário reaparecem após reiniciar, com tags/favoritos e seleção de slim/classic. Não há conversão 3D completa nem aplicação da skin/capa ao perfil do jogo; categorias como chapéus, asas e pets não têm integração.
- **Grupos:** seleção múltipla e criação estão disponíveis; grupos persistem em `localStorage`, mas ainda não há tela para listar/editar/excluir grupos.
- **Notificações:** painel, sons e preferências funcionam na sessão; as notificações são mantidas em memória, não persistidas nem enviadas pelo sistema operacional.

### Ainda falta

- Autenticação Microsoft/Minecraft, renovação de tokens e perfil online; o botão Microsoft está desativado e o lançamento é offline.
- Listagem dinâmica de versões e verificação completa de dependências/argumentos para todas as versões suportadas.
- Gerenciamento/instalação de runtimes Java, seleção de runtime por versão do Minecraft e validação em diferentes sistemas operacionais.
- Instalação de Forge, NeoForge e Quilt.
- Descoberta e gerenciamento reais de mundos e servidores, notícias e atualização de “última vez jogada”.
- Aplicação efetiva das skins/capas importadas ao perfil do jogo e pré-visualização 3D baseada no arquivo.
- Persistência das preferências, looks salvos, grupos e notificações em arquivos do app, se esse for o comportamento desejado.
- Verificação/instalação automática de atualizações e gerenciamento de pacotes de recursos.
- Internacionalização; a interface atualmente está em Português (Brasil).
- Testes automatizados da interface e testes de integração dos comandos/downloads.

## Desenvolvimento e validação

- `npm run dev`: inicia somente o servidor Vite.
- `npm run tauri dev`: inicia o app desktop em desenvolvimento.
- `npm run build`: compila a interface.
- `cargo test --manifest-path src-tauri\Cargo.toml`: executa os testes Rust.
- `cargo fmt --manifest-path src-tauri\Cargo.toml --check`: verifica formatação Rust.

Não há script de testes JavaScript configurado em `package.json`. O backend de inicialização do Minecraft atualmente tem limitações específicas do Windows, apesar de a configuração de bundle listar múltiplos alvos.
