-- Restore generated provider state using Lazy/Mason; keep the canonical lock unchanged.
local tools = {
  'gopls', 'intelephense', 'lua-language-server', 'typescript-language-server',
  'html-lsp', 'css-lsp', 'json-lsp', 'emmet-language-server', 'prettier', 'stylua',
}
local registry = require('mason-registry')
local refreshed = false
registry.refresh(function() refreshed = true end)
if not vim.wait(120000, function() return refreshed end, 100) then vim.cmd('cquit 1') end
for _, name in ipairs(tools) do
  local ok, pkg = pcall(registry.get_package, name)
  if not ok then vim.cmd('cquit 1') end
  if not pkg:is_installed() and not pkg:is_installing() then pkg:install() end
end
local complete = vim.wait(600000, function()
  for _, name in ipairs(tools) do
    if not registry.get_package(name):is_installed() then return false end
  end
  return true
end, 200)
if not complete then vim.cmd('cquit 1') end
vim.cmd('qa')
