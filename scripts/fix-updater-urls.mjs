#!/usr/bin/env node
// Reescreve as URLs do latest.json de uma release para o link público
// (github.com/<repo>/releases/download/<tag>/<arquivo>).
//
// Por quê: release criada como draft sai com URLs da API (api.github.com/.../assets/<id>),
// que caem no rate limit de 60 req/h por IP sem autenticação (403). O link público não
// tem esse limite. A assinatura (.sig) cobre só o arquivo, então trocar a URL é seguro.
//
// Uso: node scripts/fix-updater-urls.mjs v0.1.1   (precisa do `gh` autenticado)
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const tag = process.argv[2];
if (!tag) {
  console.error("uso: fix-updater-urls.mjs vX.Y.Z");
  process.exit(1);
}

const gh = (...args) => execFileSync("gh", args, { encoding: "utf8" });

// Monta a URL pela tag: em draft o `url` do asset vem como `.../download/untagged-<hash>/...`,
// que deixa de existir quando a release é publicada.
const repo =
  process.env.GITHUB_REPOSITORY ??
  gh("repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner").trim();
const publicUrl = (name) =>
  `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(name)}`;

const { assets } = JSON.parse(gh("release", "view", tag, "--json", "assets"));
const publicUrlByApiUrl = new Map(assets.map((a) => [a.apiUrl, publicUrl(a.name)]));
const publicUrlByName = new Map(assets.map((a) => [a.name, publicUrl(a.name)]));

const dir = mkdtempSync(join(tmpdir(), "ocs-latest-"));
const file = join(dir, "latest.json");
gh("release", "download", tag, "--pattern", "latest.json", "--output", file, "--clobber");

const latest = JSON.parse(readFileSync(file, "utf8"));
let changed = 0;
for (const [platform, entry] of Object.entries(latest.platforms ?? {})) {
  const name = decodeURIComponent(entry.url.split("/").pop());
  const next = publicUrlByApiUrl.get(entry.url) ?? publicUrlByName.get(name) ?? entry.url;
  if (!next.startsWith("https://github.com/")) {
    console.error(`${platform}: não achei link público para ${entry.url}`);
    process.exit(1);
  }
  if (next !== entry.url) changed++;
  entry.url = next;
  console.log(`${platform}: ${next}`);
}

if (changed === 0) {
  console.log("latest.json já usa links públicos");
  process.exit(0);
}
writeFileSync(file, JSON.stringify(latest, null, 2) + "\n");
gh("release", "upload", tag, file, "--clobber");
console.log(`latest.json atualizado (${changed} URL(s))`);
