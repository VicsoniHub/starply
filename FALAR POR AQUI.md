## Rodar e gerar o launcher

`npm install`	Baixa as peças da interface (node_modules). Rode na primeira vez e quando o package.json mudar.
`npm run tauri devn`	Abre o launcher em modo de desenvolvimento. As mudanças visuais aparecem sozinhas.
`npm run tauri build`	Gera o instalador final em src-tauri\target\release\bundle\.
`npm run tauri icon app-icon.png`	Gera todos os formatos de ícone a partir de uma imagem PNG quadrada.
`Ctrl+C`	Para o que estiver rodando no terminal. Use sempre antes de fechar o launcher no modo dev.


## Git (guardar o histórico)

`git status`	Mostra o que mudou desde o último commit. Rode antes de cada commit.
`git add .`	Marca todas as mudanças para entrarem no próximo commit.
`git commit -m "mensagem"`	Cria um ponto de retorno com a mensagem que descreve o que foi feito.
`git push`	Envia os commits para o GitHub.
`git pull`	Baixa do GitHub o que estiver lá e você não tem (útil se outra pessoa mexer no projeto).
`git log --oneline`	Lista os commits anteriores, de forma resumida. Aperte Q para sair.
`git diff`	Mostra linha por linha o que mudou nos arquivos ainda sem commit.

A rotina de cada etapa que funcionar é: git status, git add ., git commit -m "..." e git push.


## Desfazer coisas (use com cuidado)

`git restore nome-do-arquivo`	Descarta as mudanças não salvas de um arquivo e volta à versão do último commit. Não tem como desfazer.
`git restore .`	O mesmo, para todos os arquivos. Só use se tiver certeza.
`git stash`	Guarda as mudanças atuais de lado, sem perder, e deixa o projeto limpo. git stash pop as traz de volta.

Antes de qualquer desfazer, rode git status e confirme o que será afetado.


## Conferir o ambiente

`node --version`	Mostra a versão do Node.js.
`npm --version`	Mostra a versão do npm.
`rustc --version`	Mostra a versão do Rust.
`cargo --version`	Mostra a versão do Cargo (gerenciador do Rust).
`git --version`	Mostra a versão do Git.

Se algum desses der "não é reconhecido", a ferramenta não está instalada ou o terminal precisa ser reaberto (ou o computador reiniciado).


## Resolver problemas comuns

`netstat -ano | findstr :1420`	Mostra quem está usando a porta 1420 (o erro "Port 1420 is already in use"). O número no fim da linha é o PID.
`taskkill /PID 12345 /F`	Encerra o processo com aquele PID (troque o número).
`taskkill /IM node.exe /F`	Encerra todos os processos do Node.
`taskkill /IM starply.exe /F`	Encerra o launcher se ele ficou preso em segundo plano.
`Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`	Libera scripts no PowerShell. Resolve o erro do npm com "execução de scripts desabilitada".


## Navegar entre pastas

`cd nome-da-pasta`	Entra em uma pasta.
`cd ..`	Volta uma pasta.
`dir`	Lista os arquivos da pasta atual.
`cls`	Limpa a tela do terminal.
Limpar e recomeçar (quando algo estranho acontece)

`cargo clean` (dentro de src-tauri)	Apaga a pasta target. A próxima compilação demora de novo, mas resolve erros esquisitos de compilação.
Apagar node_modules e rodar npm install	Reinstala as peças da interface do zero.

## As regras de ouro
`git status` antes de commitar: confira que node_modules e src-tauri/target não aparecem.
Commit a cada etapa que funcionar, para sempre ter um ponto de retorno.
`Ctrl+C` antes de fechar o launcher no modo dev.
Mudou algo no Rust ou nas configurações (tauri.conf.json, capabilities)? Reinicie o npm run tauri dev.
Deu erro? Copie a mensagem inteira e cole na IA ou aqui.