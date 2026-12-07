import fs from "node:fs";
import path from "node:path";

const distDir = path.resolve("dist");
const mode = process.argv[2] ?? "post";

function healDuplicateDirs() {
  if (!fs.existsSync(distDir)) return;
  for (const base of ["assets", "ort-wasm"]) {
    const canonical = path.join(distDir, base);
    for (const entry of fs.readdirSync(distDir)) {
      if (entry !== base && entry.startsWith(`${base} `)) {
        const dup = path.join(distDir, entry);
        if (fs.statSync(dup).isDirectory()) {
          fs.mkdirSync(canonical, { recursive: true });
          for (const f of fs.readdirSync(dup)) {
            fs.renameSync(path.join(dup, f), path.join(canonical, f));
          }
          fs.rmdirSync(dup);
        }
      }
    }
  }
}

if (mode === "pre") {
  // Keep directory inodes intact so OneDrive / CloudStorage never renames
  // recreated folders to "assets 2" or "ort-wasm 2".
  fs.mkdirSync(path.join(distDir, "assets"), { recursive: true });
  fs.mkdirSync(path.join(distDir, "ort-wasm"), { recursive: true });
  healDuplicateDirs();

  const assetsDir = path.join(distDir, "assets");
  for (const file of fs.readdirSync(assetsDir)) {
    const fp = path.join(assetsDir, file);
    if (fs.statSync(fp).isFile()) {
      fs.unlinkSync(fp);
    }
  }
} else {
  // Give CloudStorage FileProvider a brief moment, heal any renamed folders,
  // and strictly verify every asset referenced by dist/index.html exists.
  await new Promise((r) => setTimeout(r, 400));
  healDuplicateDirs();

  const indexHtmlPath = path.join(distDir, "index.html");
  if (!fs.existsSync(indexHtmlPath)) {
    console.error("ERROR: dist/index.html is missing after vite build!");
    process.exit(1);
  }

  const html = fs.readFileSync(indexHtmlPath, "utf8");
  const refs = [...html.matchAll(/(?:src|href)="\/(assets\/[^"]+)"/g)].map(
    (m) => m[1]
  );

  if (refs.length === 0) {
    console.error("ERROR: dist/index.html contains no /assets/* references!");
    process.exit(1);
  }

  for (const rel of refs) {
    const full = path.join(distDir, rel);
    if (!fs.existsSync(full) || fs.statSync(full).size === 0) {
      console.error(`ERROR: Referenced bundle asset is missing or empty: ${full}`);
      process.exit(1);
    }
  }
  console.log(`Verified ${refs.length} dist bundle assets cleanly:`, refs.join(", "));
}
