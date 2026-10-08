#!/usr/bin/env bash
set -Eeuo pipefail
NVM_DIR="$HOME/.nvm"
export NVM_DIR
if [[ ! -d $NVM_DIR/.git ]]; then
    [[ ! -e $NVM_DIR ]] || { echo 'FAILED: existing NVM directory has unknown ownership'; exit 1; }
    git clone --branch v0.40.7 --depth 1 https://github.com/nvm-sh/nvm.git "$NVM_DIR"
fi
[[ $(git -C "$NVM_DIR" rev-parse HEAD) == f0b0c6bb0b281ceeb106c8cf9ab8fde141215092 ]] || {
    echo 'GAP: accepted NVM tag/commit mismatch; provider version must be resolved explicitly'
    exit 1
}
# NVM provider expects optional variables to be unset.
set +u
# shellcheck source=/dev/null
source "$NVM_DIR/nvm.sh"
nvm install 24.20.0
nvm alias default 24.20.0
nvm use default
set -u
[[ $(node --version) == v24.20.0 ]]
nvim --headless '+Lazy! restore' +qa
nvim --headless '+MasonInstall gopls intelephense lua-language-server typescript-language-server html-lsp css-lsp json-lsp emmet-ls prettier stylua' \
    '+lua vim.wait(600000, function() local r=require("mason-registry"); for _,p in ipairs({"gopls","intelephense","lua-language-server","typescript-language-server","html-lsp","css-lsp","json-lsp","emmet-ls","prettier","stylua"}) do if not r.get_package(p):is_installed() then return false end end; return true end, 1000)' +qa
# Provider commands may exit zero before all async downloads succeed. Verify tools.
for tool in gopls intelephense lua-language-server typescript-language-server \
    vscode-html-language-server vscode-css-language-server vscode-json-language-server \
    emmet-language-server prettier stylua; do
    [[ -x $HOME/.local/share/nvim/mason/bin/$tool ]] || { printf 'GAP Mason tool: %s\n' "$tool"; exit 1; }
done
