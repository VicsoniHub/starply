# Passo a passo: do zero até a janela do launcher rodando

Guia de início do desenvolvimento de um launcher de Minecraft Java Edition feito do zero, estilo Modrinth App, leve e fluido. Stack: **Tauri (Rust) + Svelte + TypeScript**. Os passos usam Windows; em Linux ou Mac, os passos 1 e 3 mudam um pouco.

## Antes: o que cada linguagem faz

| Parte | Linguagem | Função no launcher |
| --- | --- | --- |
| **Backend** | Rust | Baixar arquivos, ler o manifesto da Mojang, gerenciar Java, abrir o Minecraft, falar com a API do Modrinth. É o "motor". |
| **Interface** | Svelte + TypeScript | As telas, botões, listas e a lógica de mostrar as coisas. |
| **Visual** | CSS | Cores, layout e animações. A parte "estilo Modrinth" fica aqui. |

O Rust e a interface conversam por **comandos**. A interface diz "me dê a lista de versões" e o Rust vai buscar e devolve. Você não precisa dominar isso, mas entender essa divisão ajuda muito a orientar a IA.

## Passo 1: Instalar as ferramentas

Instale nesta ordem:

1. **VS Code**: o editor onde o projeto vai ficar. Baixe em code.visualstudio.com.
2. **Git**: guarda o histórico do projeto. Baixe em git-scm.com e deixe as opções padrão.
3. **Node.js (versão LTS)**: necessário para a interface. Baixe em nodejs.org.
4. **Microsoft C++ Build Tools**: o Rust precisa dele no Windows. No instalador, marque **"Desenvolvimento para desktop com C++"**.
5. **Rust**: baixe o `rustup-init.exe` em rust-lang.org/tools/install e aceite o padrão.
6. **WebView2**: o Windows 10/11 atual já costuma ter. É o "navegador" que o Tauri usa para mostrar a interface, e é por isso que o app fica leve.

Depois reinicie o computador. Abra o terminal (PowerShell) e confirme:

```
node --version
npm --version
rustc --version
cargo --version
git --version
```

Se os cinco mostrarem um número de versão, está tudo certo. Os requisitos mudam com o tempo, então confira a página oficial **v2.tauri.app/start/prerequisites** se algo falhar.

## Passo 2: Criar o projeto

No PowerShell, vá até a pasta onde quer guardar o projeto e rode:

```
npm create tauri-app@latest
```

Ele fará perguntas. Responda:

- **Project name:** o nome do seu launcher (pode mudar depois)
- **Identifier:** algo como `com.seunome.launcher`
- **Frontend language:** TypeScript / JavaScript
- **Package manager:** npm
- **UI template:** **Svelte**
- **UI flavor:** TypeScript

Depois entre na pasta e instale as dependências:

```
cd nome-do-projeto
npm install
```

## Passo 3: Rodar pela primeira vez

```
npm run tauri dev
```

**A primeira vez demora vários minutos**, porque o Rust compila tudo do zero. As próximas são rápidas. Quando terminar, uma janela vai abrir com o template padrão do Tauri. Se ela abriu, você já tem a base do launcher funcionando.

Se der erro, copie a mensagem completa e cole na IA ou no chat.

## Passo 4: Guardar no GitHub (seu "botão de desfazer")

1. Crie uma conta em github.com e um repositório **privado** novo.
2. No terminal, dentro da pasta do projeto:

```
git init
git add .
git commit -m "Projeto inicial Tauri + Svelte"
```

3. Siga as instruções que o GitHub mostra para conectar e enviar (`git remote add origin ...` e `git push`).

**Hábito importante:** sempre que uma etapa funcionar, faça um commit. Quando a IA quebrar algo, você volta ao último ponto que funcionava.

## Passo 5: Preparar a IA para trabalhar bem no projeto

Você vai usar a IA direto no código. Duas opções boas: **Claude Code** (integra ao VS Code e ao terminal) ou outro editor com IA integrada. Seja qual for, crie na raiz do projeto um arquivo chamado **`CONTEXTO.md`**. Ele funciona como um "briefing" que a IA lê antes de mexer em qualquer coisa. Exemplo:

```
# Projeto: Launcher de Minecraft Java Edition

## Objetivo
Launcher feito do zero, estilo Modrinth App, leve (pouco uso de RAM),
fluido e com animações suaves.

## Tecnologias
- Tauri 2 (Rust) no backend
- Svelte + TypeScript na interface
- CSS puro para estilo e animações (sem bibliotecas pesadas)

## Regras
- Não reutilizar código de outros launchers; implementar do zero
  usando as APIs públicas (Mojang e Modrinth).
- Explicar em português o que foi feito e como testar.
- Fazer uma funcionalidade por vez.
- Manter o código simples e comentado.
- Não adicionar dependências sem me avisar e explicar por quê.

## Estado atual
- [x] Projeto criado e rodando
```

Atualize a seção "Estado atual" conforme avança. Assim, mesmo em uma conversa nova, a IA sabe onde você está.

## Passo 6: Organizar o que você vai mostrar para a IA

Você já tem um conceito de UI e vai montar a lista de funções. Prepare agora:

1. **Imagens da UI** (esboços, prints, Figma, o que tiver). Coloque numa pasta `design/` dentro do projeto.
2. **Lista de funções**, separada em "essencial" e "depois". Para o básico, sugiro apenas:
   - Listar as versões do Minecraft
   - Baixar e abrir uma versão
   - Criar instâncias (instalações separadas)

Tudo o mais (mods, Modrinth, login, loaders) entra nas próximas etapas.

## Passo 7: Primeira tarefa para a IA

Com o projeto aberto e o `CONTEXTO.md` criado, comece pedindo algo pequeno, só a **estrutura da interface**, sem funcionalidade:

> *"Leia o CONTEXTO.md e as imagens na pasta design/. Vamos começar apenas pela interface: remova o template padrão do Tauri e crie a janela principal com a barra lateral e a área de conteúdo, seguindo meu design, com dados falsos por enquanto. Ainda não implemente nenhuma funcionalidade real. Explique o que cada arquivo criado faz."*

Teste com `npm run tauri dev`, ajuste até ficar como você quer, faça um commit e só então avance.

## Ordem das próximas etapas

1. Estrutura da interface (passo 7)
2. Buscar a lista de versões do manifesto da Mojang e mostrar na tela
3. Baixar uma versão (jar, bibliotecas e assets)
4. Baixar o Java correto automaticamente
5. Abrir o jogo em modo offline
6. Sistema de instâncias
7. Depois: loaders, Modrinth, login Microsoft e animações finais

Quando a janela estiver rodando e a interface base pronta, o próximo passo é levar a lista de funções e o conceito de UI para definir, função por função, o que pedir à IA e em que ordem.
