#!/usr/bin/env node
// Imprime a seção de uma versão do CHANGELOG.md (sem o título).
// Uso: node scripts/changelog-section.mjs 0.1.0
// Sai com erro se a versão não existir ou estiver vazia: release sem changelog não passa.
import { readFileSync } from "node:fs";

const version = process.argv[2]?.replace(/^v/, "");
if (!version) {
  console.error("uso: changelog-section.mjs X.Y.Z");
  process.exit(1);
}

const lines = readFileSync(new URL("../CHANGELOG.md", import.meta.url), "utf8").split(/\r?\n/);
const escaped = version.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const start = lines.findIndex((l) => new RegExp(`^## \\[${escaped}\\]`).test(l));
if (start === -1) {
  console.error(`CHANGELOG.md: seção [${version}] não encontrada`);
  process.exit(1);
}

const body = [];
for (const line of lines.slice(start + 1)) {
  if (/^## \[/.test(line) || /^\[[^\]]+\]:\s/.test(line)) break;
  body.push(line);
}

const text = body.join("\n").trim();
if (!text) {
  console.error(`CHANGELOG.md: seção [${version}] está vazia`);
  process.exit(1);
}
console.log(text);
