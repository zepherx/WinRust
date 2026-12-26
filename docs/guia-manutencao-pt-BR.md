# Manual de Manutenção e Uso — WinRust (`zepherx/WinRust`)

Guia completo para manter o seu fork [`zepherx/WinRust`](https://github.com/zepherx/WinRust) atualizado com o repositório oficial [`HuhDept/WinRust`](https://github.com/HuhDept/WinRust), aplicar *pull*/*merge*/*rebase*, compilar o instalador único, instalar, atualizar e desinstalar.

---

## 1. Visão Geral do Setup

| Item | Valor |
|---|---|
| Repositório oficial (`upstream`) | `https://github.com/HuhDept/WinRust.git` |
| Seu fork (`origin`) | `https://github.com/zepherx/WinRust.git` |
| Branch principal | `main` (espelho do upstream) |
| Branch com suas correções | `fix/clipboard-privacy` |
| Pasta local no Windows | `C:\Rust\WinRust` *(evite OneDrive e pastas com acento)* |
| Executável único gerado | `C:\Rust\WinRust\target\release\plugin-launcher.exe` |

### Configurar o remote `upstream` (apenas na primeira vez)

No PowerShell, dentro de `C:\Rust\WinRust`:

```powershell
git remote -v
# Se "upstream" não aparecer na lista, adicione:
git remote add upstream https://github.com/HuhDept/WinRust.git
git fetch upstream
```

---

## 2. Pull (Baixar Atualizações)

### 2.1. Baixar novidades do seu próprio fork (`origin`)

Se o histórico não foi rebaseado:

```powershell
cd C:\Rust\WinRust
git checkout fix/clipboard-privacy
git pull origin fix/clipboard-privacy
```

Se a branch remota foi **rebaseada** (reescrita de histórico com `--force-with-lease`):

```powershell
cd C:\Rust\WinRust
git fetch origin
git checkout fix/clipboard-privacy
git reset --hard origin/fix/clipboard-privacy
```

> [!WARNING]
> O comando `git reset --hard` descarta alterações locais **não commitadas**. Antes de rodá-lo, confira `git status`.

---

## 3. Atualização do Fork e Merge / Rebase com o Upstream

### 3.1. Atualizar a branch `main` com o projeto original

```powershell
cd C:\Rust\WinRust
git fetch upstream
git checkout main
git merge --ff-only upstream/main
git push origin main
```

*(Alternativa pela interface web do GitHub: acesse `https://github.com/zepherx/WinRust` e clique em **Sync fork → Update branch**, depois rode `git checkout main` e `git pull origin main` localmente.)*

### 3.2. Trazer as novidades do `main` para `fix/clipboard-privacy`

Escolha **uma** das duas opções:

#### Opção A — `rebase` (recomendado: histórico limpo, ideal para abrir PR)

```powershell
git checkout fix/clipboard-privacy
git rebase main
```

Depois do rebase, atualize a branch no GitHub com segurança:

```powershell
git push --force-with-lease origin fix/clipboard-privacy
```

#### Opção B — `merge` (mais simples, não reescreve histórico)

```powershell
git checkout fix/clipboard-privacy
git merge main
git push origin fix/clipboard-privacy
```

### 3.3. Como resolver conflitos (se aparecerem)

1. Veja quais arquivos têm conflito:
   ```powershell
   git status
   ```
2. Abra cada arquivo indicado e procure os marcadores `<<<<<<<`, `=======`, `>>>>>>>`. Mantenha o código correto e remova os marcadores.
3. Marque como resolvido e conclua:
   * Se estava em **rebase**:
     ```powershell
     git add <arquivo-resolvido>
     git rebase --continue
     ```
     *(Para desistir e voltar ao estado anterior: `git rebase --abort`)*
   * Se estava em **merge**:
     ```powershell
     git add <arquivo-resolvido>
     git commit
     ```
     *(Para desistir e voltar ao estado anterior: `git merge --abort`)*

---

## 4. Criar o Arquivo Único de Instalação

O WinRust empacota todos os plugins dentro de **um único executável autocontido** (`plugin-launcher.exe`, equivalente ao `WinRust.exe` das Releases oficiais).

### Pré-requisitos

* **Rust >= 1.95** (toolchain MSVC): `rustup update stable`
* **Visual Studio Build Tools** com **Desenvolvimento para desktop com C++** e **Windows 10/11 SDK**
* **Python 3** *(opcional, para os scripts de checagem)*

### Gerar o executável único

```powershell
cd C:\Rust\WinRust

# Feche o instalador se estiver aberto (evita erro "Access is denied")
Stop-Process -Name plugin-launcher -ErrorAction SilentlyContinue

# Compila todos os plugins, copia para payload\ e embute tudo em um único .exe
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

Saída gerada:
* **`C:\Rust\WinRust\target\release\plugin-launcher.exe`**

Se quiser copiar para a Área de Trabalho com o nome `WinRust.exe`:

```powershell
Copy-Item "C:\Rust\WinRust\target\release\plugin-launcher.exe" "$env:USERPROFILE\Desktop\WinRust.exe" -Force
```

*(Esse arquivo não depende da pasta `payload\` nem do repositório para rodar.)*

> [!TIP]
> Se precisar recompilar **apenas** os plugins (sem reempacotar o instalador):
> ```powershell
> powershell -ExecutionPolicy Bypass -File scripts\build-plugins.ps1
> ```

---

## 5. Verificações e Testes

### Bateria completa (Clippy + testes de ambos os projetos)

```powershell
cd C:\Rust\WinRust
powershell -ExecutionPolicy Bypass -File scripts\check.ps1
python -X utf8 scripts\check-adr-lines.py
python -X utf8 scripts\check-zh-tw.py
```

### Verificar apenas o `rust-search` (onde está a correção de clipboard)

```powershell
cd C:\Rust\WinRust\plugins\rust-search
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

### Se algum teste do workspace falhar de forma anormal

Execute o pacote com 1 thread e sem capturar saída para identificar exatamente qual teste falhou:

```powershell
cargo test --locked -p winrust-common --lib -- --test-threads=1 --nocapture
cargo test --locked -p topbar --bin topbar -- --test-threads=1 --nocapture
```

---

## 6. Instalação

### 6.1. Pelo instalador gráfico

Execute `C:\Rust\WinRust\target\release\plugin-launcher.exe` como Administrador e marque apenas os componentes desejados.

### 6.2. Pela linha de comando (PowerShell como Administrador)

Listar o que está instalado / disponível:

```powershell
& "C:\Rust\WinRust\target\release\plugin-launcher.exe" list
```

Instalar componentes específicos:

```powershell
& "C:\Rust\WinRust\target\release\plugin-launcher.exe" install rust-search topbar rtaskmgr-win32 rust-settings rust-shortcuts rust-explorer-app --yes
```

Principais nomes de componentes:

| Nome CLI | Descrição | Observação |
|---|---|---|
| `topbar` | Barra de tarefas WinRust | Inclui histórico `Win+V` em RAM que ignora senhas |
| `rust-search` | Pesquisa NTFS (`Alt+Space`) + mods | Contém a correção de privacidade do clipboard |
| `rtaskmgr-win32` | Gerenciador de Tarefas | — |
| `rust-settings` | Configurações | — |
| `rust-shortcuts` | Atalhos | — |
| `rust-explorer-app` | Gerenciador de arquivos (app avulso) | **Não** substitui o Explorer do Windows |
| `rust-explorer` | Substituir o Explorer do Windows | Opcional; exige `topbar` instalado antes |
| `wintools` | Bloco de Notas, Calculadora, etc. | Usa IFEO `Debugger` (pode gerar falso positivo no Kaspersky) |
| `wiztree` | Análise de disco | — |
| `photoview` | Visualizador de fotos | — |
| `debloat` | Desativar telemetria/serviços | Evite os grupos `vbs` e `defender` se priorizar segurança |
| `purge` | Remover apps da Store | **Irreversível** |

### 6.3. Atualizar apenas um componente já instalado

```powershell
cd C:\Rust\WinRust
powershell -ExecutionPolicy Bypass -File scripts\update-plugin.ps1 rust-search
```

Confira o log de resultado em:
```powershell
Get-Content "$env:ProgramData\plugin-launcher\install.log" -Tail 30 -Encoding UTF8
```

### 6.4. Ativar o mod de histórico de clipboard (em RAM)

```powershell
New-Item -ItemType Directory -Force "$env:APPDATA\WinRust\mods" | Out-Null
Copy-Item "C:\Rust\WinRust\mods\clipboard-history.rhai" "$env:APPDATA\WinRust\mods\clipboard-history.rhai" -Force

# Remove arquivo antigo em texto puro, se existir
Remove-Item "$env:APPDATA\WinRust\mods\data\clipboard-history.txt" -ErrorAction SilentlyContinue
```

> [!TIP]
> Para desativar atualizações automáticas em segundo plano (recomendado se você compila sua própria build):
> ```powershell
> & "C:\Rust\WinRust\target\release\plugin-launcher.exe" autoupdate off
> ```

---

## 7. Desinstalação

Execute no **PowerShell como Administrador**.

### 7.1. Desinstalar tudo (recomendado)

Remove todos os componentes na ordem reversa segura (`rust-explorer` antes de `topbar`) e restaura as configurações originais do Windows:

```powershell
& "C:\Rust\WinRust\target\release\plugin-launcher.exe" rollback --yes
```

Depois, **reinicie o computador**.

### 7.2. Desinstalar apenas um componente

```powershell
& "C:\Rust\WinRust\target\release\plugin-launcher.exe" uninstall <nome>
```

*(Se o `rust-explorer` estiver instalado, remova-o antes do `topbar`.)*

### 7.3. Limpeza opcional de dados do usuário (mods e cache)

```powershell
Remove-Item "$env:APPDATA\WinRust" -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item "$env:LOCALAPPDATA\WinRust" -Recurse -Force -ErrorAction SilentlyContinue
```

### 7.4. Conferir se o Explorer nativo voltou ao normal

```powershell
Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon" -Name AutoRestartShell | Select-Object AutoRestartShell
```

Valor esperado: **`1`**. Se estiver `0` após remover o `rust-explorer`, restaure com:

```powershell
reg add "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon" /v AutoRestartShell /t REG_DWORD /d 1 /f
```

---

## 8. Solução de Problemas Comuns

| Sintoma | Causa / Solução |
|---|---|
| `Expected build output not found` em caminho com acento (`Área de Trabalho`) | Já corrigido no `scripts\build-plugins.ps1` da branch `fix/clipboard-privacy` (UTF-8 forçado). Recomenda-se manter o projeto em `C:\Rust\WinRust`. |
| Instalador travado em `Substituir o Explorer` | Já corrigido com timeout de 30 s no `shortcut()` em `src/install/mod.rs`. Se acontecer com build antiga, encerre o `powershell.exe` filho que referencia `rs-overlay.lnk`. |
| Kaspersky `HEUR:Trojan.Multi.Ifeodeb.a` em `mmc.exe:Debugger` | Falso positivo heurístico do componente **`wintools`**, que usa IFEO `Debugger` para redirecionar `notepad.exe`, `calc.exe`, `regedit.exe`, `mmc.exe` e `wmplayer.exe`. Desinstale com `uninstall wintools` ou adicione exclusão após confirmar o valor da chave. |
| `Access is denied` ao compilar | Feche processos em execução (`Stop-Process -Name plugin-launcher,rs-launcher -ErrorAction SilentlyContinue`). |
| `cargo clippy` falha com `unnecessary_lazy_evaluations` no Rust 1.101.0 | Já corrigido nos commits da branch `fix/clipboard-privacy` (`view-bar-spotify` usando `.then_some(...)`). |
