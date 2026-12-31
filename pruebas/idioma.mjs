// Avisa de lo que falta por traducir: `node pruebas/idioma.mjs`. Sin dependencias.
import { readFileSync, readdirSync } from "node:fs";
const root = new URL("../", import.meta.url), read = (p) => readFileSync(new URL(p, root), "utf8");
const { default: words, engine } = await import(new URL("ui/en.js", root));
const code = read("ui/app.js").replace(/^\s*(\/\/|\/?\*).*$/gm, "");
const missing = [];

/** Lee una plantilla desde su comilla y devuelve la clave, con {0}, {1}… en los huecos. */
function template(i) {
  let key = "", n = 0;
  for (i++; code[i] !== "`"; i++) {
    if (code[i] === "\\") key += JSON.parse(`"\\${code[++i]}"`);
    else if (code[i] === "$" && code[i + 1] === "{") {
      let depth = 1;
      for (i += 2; depth; i++) {
        if (code[i] === "`") i = template(i).end;
        else if (code[i] === '"') while (code[++i] !== '"') if (code[i] === "\\") i++;
        if (code[i] === "{") depth++;
        if (code[i] === "}") depth--;
      }
      i--;
      key += `{${n++}}`;
    } else key += code[i];
  }
  return { key, end: i };
}
for (const m of code.matchAll(/\btr`/g)) { const { key } = template(m.index + 2); if (!(key in words)) missing.push(`app.js, tr: ${key}`); }
for (const m of code.matchAll(/\btr\(("(?:[^"\\]|\\.)*")/g)) if (!(JSON.parse(m[1]) in words)) missing.push(`app.js, tr: ${m[1]}`);
// Texto con pinta de castellano que no pasa por tr()
for (const m of code.matchAll(/(tr\()?"((?:[^"\\\n]|\\.)*[áéíóúñ¿¡«][^"\n]*)"/g)) if (!m[1] && !/[`{}]|Imágenes|Vídeos|Música|^(volverá|moverá)n?$/.test(m[2])) missing.push(`app.js, sin tr: ${m[2]}`);

// Mensajes del motor: {x} pasa a {0}, {1}…
for (const dir of ["core/src/", "app/src/"]) for (const file of readdirSync(new URL(dir, root))) {
  const src = read(dir + file).split("#[cfg(test)]")[0].replace(/^\s*\/\/.*$/gm, "").replace(/log::note\([^;]*;/g, "").replace(/\.expect\("[^"]*"\)/g, "").replace(/pick\("[^"]*", "[^"]*"\)/g, "");
  for (const m of src.matchAll(/"((?:[^"\\\n]|\\.)*)"/g)) {
    if (!/[áéíóúñ¿«]|^[A-ZÁÉÍÓÚ][a-z]+ [a-z]+ /.test(m[1]) || /^\{|^«|panic|desconocida|estar vacío|^[A-Z]:|Software\\/.test(m[1])) continue;
    let n = 0;
    const key = m[1].replace(/\{[^}]*\}/g, () => `{${n++}}`).replace(/\\\\/g, "\\");
    if (!(key in engine) && !(key in words)) missing.push(`${file}: ${key}`);
  }
}
console.log(missing.length ? [...new Set(missing)].join("\n") : "Todo traducido");
process.exitCode = missing.length ? 1 : 0;
