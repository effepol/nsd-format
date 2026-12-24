// SPDX-License-Identifier: MIT
// A.2 e A.3 (CONTRATTO.md §4.8): il pacchetto nel browser.
//
//   node chromium.mjs <pacchetto> <file.dst> [--limite 12] [--attesi attesi.txt] [--nome nome]
//
// <pacchetto> è la cartella di `wasm-bindgen --target web`. A.3: modulo e
// colla JavaScript compressi con gzip, al massimo 1,5 MB. A.2: il file passa
// tre volte in un Web Worker di Chromium senza interfaccia; vale la più lenta,
// e il `.nsd` deve avere la stessa impronta del motore nativo. Nessuna
// dipendenza: solo Node e un Chromium (`CHROME`, altrimenti `google-chrome`).
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { cpus, tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { gzipSync } from "node:zlib";

const PACCHETTO = 1_500_000; // byte
const GIRI = 3;
const ATTESA = 180_000; // ms, poi il browser è fermo

const { values: o, positionals: p } = parseArgs({
  allowPositionals: true,
  options: {
    limite: { type: "string", default: "12" },
    attesi: { type: "string" },
    nome: { type: "string" },
  },
});
if (p.length !== 2) {
  console.error("uso: node chromium.mjs <pacchetto> <file.dst> [--limite s] [--attesi file] [--nome nome]");
  process.exit(1);
}
const [cartella, dst] = p.map((x) => resolve(x));
const nome = o.nome ?? basename(dst);
const parti = readdirSync(cartella).filter((f) => f.endsWith(".wasm") || f.endsWith(".js"));
const colla = parti.find((f) => f.endsWith(".js"));
let male = false;
const riga = (id, testo, bene) => {
  console.log(`${id} ${testo}: ${bene ? "bene" : "MALE"}`);
  male ||= !bene;
};

let peso = 0;
for (const f of parti) {
  const testo = readFileSync(join(cartella, f));
  const z = gzipSync(testo, { level: 9 }).length;
  console.log(`  ${f}: ${testo.length} byte, gzip ${z}`);
  peso += z;
}
riga("A.3", `pacchetto ${(peso / 1e6).toFixed(2)} MB con gzip (limite ${PACCHETTO / 1e6})`, peso <= PACCHETTO);

const LAVORO = `
import init, { recognize } from "/p/${colla}";
onmessage = async ({ data }) => {
  try {
    const t0 = performance.now();
    await init();
    const t1 = performance.now();
    const tempi = [];
    let r;
    for (let i = 0; i < ${GIRI}; i++) {
      const t = performance.now();
      r = recognize(new Uint8Array(data), ${JSON.stringify(nome)});
      tempi.push(performance.now() - t);
    }
    postMessage({ avvio: t1 - t0, tempi, nsd: r.nsd, summary: r.summary });
  } catch (e) {
    postMessage({ errore: String(e) });
  }
};`;
const PAGINA = `<!doctype html><meta charset="utf-8"><script type="module">
const manda = (x) => fetch("/esito", { method: "POST", body: JSON.stringify(x) });
const w = new Worker("/lavoro.js", { type: "module" });
w.onmessage = (e) => manda({ ...e.data, browser: navigator.userAgent });
w.onerror = (e) => manda({ errore: e.message || "il Web Worker non parte" });
const b = await (await fetch("/dst")).arrayBuffer();
w.postMessage(b, [b]);
</script>`;

const esito = await new Promise((fatto) => {
  const server = createServer((q, r) => {
    const dai = (tipo, corpo) => {
      r.writeHead(200, { "content-type": tipo });
      r.end(corpo);
    };
    const parte = parti.find((f) => q.url === `/p/${f}`);
    if (q.url === "/") dai("text/html", PAGINA);
    else if (q.url === "/lavoro.js") dai("text/javascript", LAVORO);
    else if (q.url === "/dst") dai("application/octet-stream", readFileSync(dst));
    else if (parte) dai(parte.endsWith(".js") ? "text/javascript" : "application/wasm", readFileSync(join(cartella, parte)));
    else if (q.url === "/esito") {
      const pezzi = [];
      q.on("data", (x) => pezzi.push(x));
      q.on("end", () => {
        dai("text/plain", "");
        chiudi(JSON.parse(Buffer.concat(pezzi)));
      });
    } else r.writeHead(404).end();
  });
  const profilo = mkdtempSync(join(tmpdir(), "chromium-"));
  let browser;
  const chiudi = (x) => {
    clearTimeout(sveglia);
    browser?.removeAllListeners();
    browser?.once("exit", () => rmSync(profilo, { recursive: true, force: true, maxRetries: 5 }));
    browser?.kill();
    server.close();
    server.closeAllConnections();
    fatto(x);
  };
  const sveglia = setTimeout(() => chiudi({ errore: "il browser non risponde" }), ATTESA);
  server.listen(0, "127.0.0.1", () => {
    browser = spawn(
      process.env.CHROME ?? "google-chrome",
      ["--headless=new", "--no-sandbox", "--no-first-run", "--disable-gpu", "--disable-dev-shm-usage",
        `--user-data-dir=${profilo}`, `http://127.0.0.1:${server.address().port}/`],
      { stdio: "ignore" },
    );
    browser.once("error", (e) => chiudi({ errore: e.message }));
    browser.once("exit", (c) => chiudi({ errore: `il browser si è chiuso (${c})` }));
  });
});

if (esito.errore) {
  riga("A.2", esito.errore, false);
} else {
  const s = (ms) => `${(ms / 1000).toFixed(2)} s`;
  const peggio = Math.max(...esito.tempi);
  console.log(`  ${/Chrome\/[\d.]+/.exec(esito.browser)?.[0]}, ${cpus()[0].model}`);
  console.log(`  avvio del modulo ${s(esito.avvio)}, giri ${esito.tempi.map(s).join(", ")}`);
  riga("A.2", `${nome}, ${esito.summary.stitches} punti in ${s(peggio)} (limite ${o.limite} s)`, peggio <= 1000 * Number(o.limite));
  if (o.attesi) {
    const sha = createHash("sha256").update(esito.nsd).digest("hex");
    const atteso = readFileSync(o.attesi, "utf8").split("\n").map((l) => l.trim().split(/\s+/)).find((l) => l[0] === nome.replace(/\.\w+$/, ""));
    riga("A.1", `${nome} nel browser, come il nativo`, atteso?.[1] === sha);
  }
}
process.exit(male ? 1 : 0);
