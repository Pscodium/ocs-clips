#!/usr/bin/env node
// Sincroniza a versão do app em todos os manifests.
// Uso: node .claude/skills/release/scripts/bump-version.mjs 0.1.0
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { execSync } from "node:child_process";

const version = process.argv[2];
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version ?? "")) {
  console.error("uso: bump-version.mjs X.Y.Z");
  process.exit(1);
}

const updated = [];
const missing = [];

// Troca só o valor de "version" no nível raiz, preservando a formatação do arquivo.
function editJsonVersion(path) {
  if (!existsSync(path)) return missing.push(path);
  const raw = readFileSync(path, "utf8");
  if (typeof JSON.parse(raw).version !== "string") {
    console.error(`${path}: sem "version" no nível raiz`);
    process.exit(1);
  }
  const next = raw.replace(/^(\s{2}"version"\s*:\s*")[^"]*(")/m, `$1${version}$2`);
  if (JSON.parse(next).version !== version) {
    console.error(`${path}: não consegui trocar a versão raiz`);
    process.exit(1);
  }
  writeFileSync(path, next);
  updated.push(path);
}

editJsonVersion("package.json");
editJsonVersion("src-tauri/tauri.conf.json");

const cargo = "src-tauri/Cargo.toml";
if (existsSync(cargo)) {
  const raw = readFileSync(cargo, "utf8");
  // só a primeira `version =` dentro de [package]
  const re = /(\[package\][\s\S]*?^version\s*=\s*")[^"]+(")/m;
  const next = raw.replace(re, `$1${version}$2`);
  if (!re.test(raw)) {
    console.error(`não achei version em [package] de ${cargo}`);
    process.exit(1);
  }
  writeFileSync(cargo, next);
  updated.push(cargo);
  try {
    execSync("cargo update -p ocs-clips --offline", { stdio: "inherit" });
    updated.push("Cargo.lock");
  } catch {
    console.warn("aviso: cargo update falhou; rode `cargo check` para atualizar o Cargo.lock");
  }
} else {
  missing.push(cargo);
}

console.log(`versão ${version}`);
for (const f of updated) console.log(`  ✔ ${f}`);
for (const f of missing) console.log(`  – ${f} (não existe, ignorado)`);
