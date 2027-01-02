<p align="center"><a href="../../README.md">Castellano</a> · <a href="README.en.md">English</a> · <b>Português (Brasil)</b> · <a href="README.fr.md">Français</a> · <a href="README.de.md">Deutsch</a> · <a href="README.it.md">Italiano</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ja.md">日本語</a></p>

<p align="center"><img src="../logo.png" width="128" alt="ReFile"></p>

<h1 align="center">ReFile</h1>

<p align="center"><b>Um explorador que organiza suas pastas e sabe deixar tudo como estava.</b><br>Abas, dois painéis, arquivos compactados que se abrem como pastas e prévia com <kbd>Espaço</kbd>.<br>Para Windows 11, escrito em Rust.</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>8×</h3>mais rápido ao copiar 10.000 arquivos pequenos<br><sub>1,37 s; Explorador de Arquivos: 11,3 s</sub></td>
    <td align="center" width="25%"><h3>1,3 s</h3>para guardar um download na pasta certa<br><sub>depois que o navegador termina</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>de memória ao lado do relógio, sem janela<br><sub>enquanto vigia suas pastas</sub></td>
    <td align="center" width="25%"><h3>0</h3>arquivos excluídos sem você pedir<br><sub>quarentena, Lixeira e desfazer</sub></td>
  </tr>
</table>

![O explorador com a pasta Downloads aberta](../explorer.png)

- **Organiza com as suas regras.** Cada pasta tem as dela, e os arquivos novos podem ir para o lugar assim que chegam.
- **Tudo pode ser desfeito.** Cada organização deixa um ponto de restauração, e o ReFile nunca exclui nem sobrescreve seus arquivos por conta própria.
- **Copia até 8 vezes mais rápido que o Windows** quando há muitos arquivos pequenos.
- **Seus arquivos não saem do seu PC.** Sem contas, sem nuvem e sem telemetria. Só usa a Internet para procurar novas versões no GitHub, e isso pode ser desligado.

> **Primeira versão.** É nova: se algo não funcionar como você espera, abra uma [issue](https://github.com/DannyGT97/ReFile/issues).

O programa está em inglês e espanhol; ainda não há versão em português.

## Baixar

Em [Releases](https://github.com/DannyGT97/ReFile/releases/latest), para Windows 11 de 64 bits:

| Arquivo | Para quem |
|---|---|
| `ReFile-installer.exe` | Recomendado. O instalador: só para o seu usuário, sem precisar de permissão de administrador |
| `ReFile-portable.exe` | Um único arquivo que funciona sem instalar. Ele não pode iniciar com o Windows nem abrir suas pastas: para isso, use o instalador |

Os dois se atualizam do mesmo jeito e guardam configurações, regras e pontos de restauração em `%LOCALAPPDATA%\ReFile-datos`. Desinstalar o ReFile não exclui essa pasta, porque pode haver arquivos seus na quarentena.

O programa não é assinado com um certificado pago, então o Windows pode avisar na primeira vez que o fornecedor é desconhecido.

## Comparado com o Explorador de Arquivos

### Velocidade de cópia

| Cópia | Explorador de Arquivos | robocopy (8 threads) | ReFile | Em relação ao Explorador |
|---|---:|---:|---:|---:|
| 10.000 arquivos de 4 KB | 11,3 s | 3,6 s | **1,37 s** | 8,2 vezes mais rápido |
| Um arquivo de 4,3 GB | 2,11 s | 1,56 s | **1,44 s** | 1,5 vez mais rápido |

Medido em um Intel i5-13500, de uma unidade NVMe para outra. Para o Explorador foi usada a cópia do Windows que mostra a mesma janela de progresso. São resultados de um único computador: em um HD ou pen drive a diferença pode ser bem menor. Não foram comparados abrir pastas, pesquisar, excluir nem extrair.

### Recursos

| | Explorador de Arquivos | ReFile |
|---|:---:|:---:|
| Abas, desfazer, Lixeira, miniaturas | Sim | Sim |
| Dois painéis na mesma aba | Não | Sim |
| Organizar uma pasta com regras | Não | Sim |
| Guardar downloads automaticamente | Não | Sim |
| Voltar ao que era antes de organizar | Não | Sim |
| Formatar um disco com cópia prévia conferida | Não | Sim |
| Mapa do que ocupa espaço | Não | Sim |
| Encontrar arquivos duplicados | Não | Sim |
| Tamanho das pastas na lista | Não | Sim, quando pedido |
| Renomear muitos arquivos com prévia | Não | Sim |
| Adicionar, remover e renomear dentro de um ZIP | Sim | Sim, e pode ser desfeito |
| O mesmo dentro de um 7z | Não | Sim |
| Pastas de rede, OneDrive e celulares | Sim | Sem integração própria |
| Arrastar arquivos para outros programas | Sim | Sim |
| Abrir as pastas do Windows e Win+E | Sim | Sim, se você ativar |
| Exibições em lista e em colunas | Sim | Ainda não |

## O que faz

![Proposta para organizar uma pasta](../proposal.png)

- **Organizar pastas.** Primeiro você vê uma proposta: o que vai, para onde e o que fica. Nada é tocado até você aceitar.
- **Regras por pasta**, por extensão, texto no nome, idade ou tamanho, com destinos como `Pictures/{year}`.
- **Organização automática.** Um download concluído vai para o lugar cerca de um segundo depois. Se você não estiver olhando o ReFile, uma notificação do Windows avisa, com um botão para desfazer.
- **Voltar atrás nas regras de cada pasta.** Um botão deixa a pasta como antes de ser organizada, ou só como antes da última vez. Antes de mover qualquer coisa, é possível fazer uma cópia verificada em outra unidade.
- **Projetos e programas ficam intactos.** Uma pasta com `.git`, `package.json` ou arquivos `.dll`, por exemplo, nunca é desmontada.
- **Explorador** com abas, dois painéis, prévia com a barra de espaço, pesquisa em subpastas e renomeação em lote.
- **Nomes repetidos:** manter os dois, substituir ou pular. O que é substituído vai para a Lixeira.
- **Lixeira** dentro do ReFile: ver, restaurar, excluir para sempre ou esvaziar.
- **Compactados como pastas:** ZIP, 7z, RAR e TAR. ZIP e 7z podem ser alterados sem extrair.
- **Uso do disco** em um mapa de cores, e arquivos duplicados.
- **Atualizações** pelas releases deste repositório, aceitas só com a assinatura do autor.
- **No lugar do Explorador**, se você quiser: pastas, Win+E, Lixeira e Este Computador abrem no ReFile. Vem desligado, só existe na versão instalada e é desfeito ao desligar ou desinstalar. Para abrir na hora, o ReFile mantém uma janela pronta, que ocupa cerca de 70 MB em vez de 9.

![Regras de uma pasta, com a organização automática e o botão para deixá-la como estava](../rules.png)

![Grade com miniaturas e painel de detalhes](../grid.png)

![Mapa de cores do que cada pasta ocupa](../disk-usage.png)

## Formatar um disco

- **Formatar discos** internos e externos em NTFS, exFAT ou FAT32. É preciso digitar o nome do disco, e o do Windows nunca pode ser escolhido.
- **Cópia prévia do disco inteiro** em outro, conferida arquivo por arquivo. Se um falhar, nada é formatado. Ela é devolvida em Restore points.
- **Formatar não tem volta.** Apaga o disco inteiro sem passar pela Lixeira. Na dúvida, faça a cópia prévia.

<table>
  <tr><td width="50%"><img src="../format.png" alt="Formatar um disco"><br><sub>Formatar um disco</sub></td><td width="50%"><img src="../restore-points.png" alt="Cópias de discos em Restore points"><br><sub>Cópias de discos em Restore points</sub></td></tr>
</table>

## Aparência e canais

- **Janela translúcida**, com a transparência que você quiser, ou nenhuma.
- **Dois canais de atualização**, em Settings › Updates. O estável traz só versões totalmente testadas. O experimental traz as novidades antes, inacabadas: podem falhar. Essas versões estão em [Releases](https://github.com/DannyGT97/ReFile/releases), marcadas como "Pre-release".

<table>
  <tr><td width="50%"><img src="../appearance.png" alt="Transparência e tema em Appearance"><br><sub>Transparência e tema em Appearance</sub></td><td width="50%"><img src="../updates.png" alt="Canais em Updates"><br><sub>Canais em Updates</sub></td></tr>
</table>

## Limites

- Só organiza pastas em unidades locais **NTFS**, porque voltar atrás depende disso. Nas outras funciona como explorador.
- Recusa-se a organizar pastas do Windows, de programas e a raiz da sua pasta de usuário.
- `{year}` e `{month}` vêm da data de modificação, não da data em que a foto foi tirada.
- Um ponto de restauração não é um backup: se a unidade falhar e você não tiver feito a cópia prévia em outra, não há de onde recuperar.

## Segurança

- Um arquivo compactado não consegue escrever fora da sua pasta, incluir links nem ocupar mais do que declara.
- O que é extraído, e o que é copiado de uma ISO baixada, mantém a marca de "baixado da Internet" que faz o Windows avisar antes de abrir.
- O ReFile só carrega bibliotecas e programas do Windows pelo caminho completo, mesmo que haja outros com o mesmo nome na sua pasta.
- O ícone de um atalho não é desenhado se para isso for preciso contatar outro computador.
- Atualizações só são aceitas com a assinatura do autor.

Se encontrar uma falha de segurança, abra uma [issue](https://github.com/DannyGT97/ReFile/issues) dizendo apenas que a encontrou, sem detalhes, e eu direi como enviá-los em particular.

## Se algo der errado

O ReFile guarda um registro de erros só no seu PC. Abra em Settings › About › "Open log". Ele pode conter nomes dos seus arquivos: confira antes de anexá-lo a uma [issue](https://github.com/DannyGT97/ReFile/issues).

Se um dia o Windows deixar de abrir pastas, por exemplo porque um antivírus excluiu o ReFile enquanto ele substituía o Explorador, este comando do PowerShell as devolve:

```powershell
Remove-Item -Recurse -ErrorAction SilentlyContinue "HKCU:\Software\Classes\Folder\shell\open", "HKCU:\Software\Classes\Folder\shell\explore", "HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow", "HKCU:\Software\Classes\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\shell\open", "HKCU:\Software\Classes\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\open"
```

## Compilar

Você precisa do Windows 11, do [Rust](https://rustup.rs) e das ferramentas de C++ do Visual Studio.

```powershell
cargo build --release -p refile --features tauri/custom-protocol
```

O programa fica em `target\release\refile.exe`. Compilar ocupa vários GB; `.\limpiar.ps1` apaga tudo, menos o programa. Para rodar os testes:

```powershell
cargo test --workspace
```

O código e os comentários estão em espanhol. A interface é inspirada no [RustyFiles](https://github.com/gelenmedya/rustyfiles). O ReFile é um projeto à parte.

## Licença

© 2026 [DannyGT97](https://github.com/DannyGT97). O ReFile é software livre sob a [GPL v3](../../LICENSE) e os termos adicionais de [NOTICE](../../NOTICE).

Você pode usar, modificar e compartilhar. Se distribuir o ReFile ou algo baseado nele, deve publicar o código sob a mesma licença, dizer que é uma versão modificada se a tiver alterado e manter este aviso no código e nos avisos legais que o programa mostrar:

> Based on ReFile by DannyGT97 (https://github.com/DannyGT97/ReFile)
