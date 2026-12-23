import fs from 'fs';
import path from 'path';
import zlib from 'zlib';
import crypto from 'crypto';
import http from 'http';

const args = process.argv.slice(2);
const requireWasm = args.includes('--require-wasm');
const serveIndex = args.indexOf('--serve');
const port = serveIndex !== -1 ? parseInt(args[serveIndex + 1], 10) : 8080;

const distDir = 'web/dist';
const srcDir = 'web';
const sharedDir = 'shared';
const wasmSrc = 'target/wasm32-unknown-unknown/release/cg50_wasm.wasm';

function ensureDir(dir) {
  if (!fs.existsSync(dir)) {
    fs.mkdirSync(dir, { recursive: true });
  }
}

function crc32(buf) {
  let c = 0xffffffff;
  for (let n = 0; n < buf.length; n++) {
    c = (c >>> 8) ^ table[(c ^ buf[n]) & 0xff];
  }
  return (c ^ 0xffffffff) >>> 0;
}

const table = new Uint32Array(256);
for (let i = 0; i < 256; i++) {
  let c = i;
  for (let j = 0; j < 8; j++) {
    c = (c & 1) ? (0xedb88320 ^ (c >>> 1)) : (c >>> 1);
  }
  table[i] = c;
}

function createPng(width, height, color) {
  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 2; // color type (RGB)
  ihdr[10] = 0; // compression
  ihdr[11] = 0; // filter
  ihdr[12] = 0; // interlace

  const ihdrCrc = crc32(Buffer.concat([Buffer.from('IHDR'), ihdr]));
  const ihdrChunk = Buffer.alloc(4 + 4 + ihdr.length + 4);
  ihdrChunk.writeUInt32BE(ihdr.length, 0);
  ihdrChunk.write('IHDR', 4);
  ihdr.copy(ihdrChunk, 8);
  ihdrChunk.writeUInt32BE(ihdrCrc, 8 + ihdr.length);

  const rawData = Buffer.alloc(height * (1 + width * 3));
  for (let y = 0; y < height; y++) {
    rawData[y * (1 + width * 3)] = 0; // filter none
    for (let x = 0; x < width; x++) {
      const offset = y * (1 + width * 3) + 1 + x * 3;
      rawData[offset] = color[0];
      rawData[offset + 1] = color[1];
      rawData[offset + 2] = color[2];
    }
  }

  const idatData = zlib.deflateSync(rawData);
  const idatCrc = crc32(Buffer.concat([Buffer.from('IDAT'), idatData]));
  const idatChunk = Buffer.alloc(4 + 4 + idatData.length + 4);
  idatChunk.writeUInt32BE(idatData.length, 0);
  idatChunk.write('IDAT', 4);
  idatData.copy(idatChunk, 8);
  idatChunk.writeUInt32BE(idatCrc, 8 + idatData.length);

  const iendCrc = crc32(Buffer.from('IEND'));
  const iendChunk = Buffer.alloc(4 + 4 + 4);
  iendChunk.writeUInt32BE(0, 0);
  iendChunk.write('IEND', 4);
  iendChunk.writeUInt32BE(iendCrc, 8);

  return Buffer.concat([signature, ihdrChunk, idatChunk, iendChunk]);
}

function build() {
  ensureDir(distDir);
  ensureDir(path.join(distDir, 'assets'));
  ensureDir(path.join(distDir, 'src'));

  // Copy real calculator icons if present, fallback to solid placeholder
  for (const size of [180, 192, 512]) {
    const srcIcon = path.join(srcDir, 'assets', `icon-${size}.png`);
    const dstIcon = path.join(distDir, 'assets', `icon-${size}.png`);
    if (fs.existsSync(srcIcon)) {
      fs.copyFileSync(srcIcon, dstIcon);
    } else {
      fs.writeFileSync(dstIcon, createPng(size, size, [26, 26, 26]));
    }
  }

  // Copy files
  fs.copyFileSync(path.join(srcDir, 'index.html'), path.join(distDir, 'index.html'));
  fs.copyFileSync(path.join(srcDir, 'manifest.webmanifest'), path.join(distDir, 'manifest.webmanifest'));

  const srcFiles = fs.readdirSync(path.join(srcDir, 'src'));
  srcFiles.forEach(file => {
    fs.copyFileSync(path.join(srcDir, 'src', file), path.join(distDir, 'src', file));
  });

  fs.copyFileSync(path.join(sharedDir, 'keypad-layout.json'), path.join(distDir, 'keypad-layout.json'));

  if (fs.existsSync(wasmSrc)) {
    fs.copyFileSync(wasmSrc, path.join(distDir, 'cg50_wasm.wasm'));
  } else {
    if (requireWasm) {
      console.error('Error: WASM file not found and --require-wasm is set.');
      process.exit(1);
    } else {
      console.warn('Warning: WASM file not found. Skipping copy.');
    }
  }

  // Generate sw.js from source template and content-hash all precached assets
  const swTemplate = fs.readFileSync(path.join(srcDir, 'sw.template.js'), 'utf8');
  const files = [];
  function walkDir(dir) {
    const list = fs.readdirSync(dir).sort();
    list.forEach(file => {
      const filePath = path.join(dir, file);
      const stat = fs.statSync(filePath);
      if (stat && stat.isDirectory()) {
        walkDir(filePath);
      } else {
        const rel = path.relative(distDir, filePath).replace(/\\/g, '/');
        if (rel !== 'sw.js' && rel !== 'sw.template.js') {
          files.push(rel);
        }
      }
    });
  }
  walkDir(distDir);

  const hasher = crypto.createHash('sha256');
  for (const rel of files) {
    hasher.update(rel);
    hasher.update(fs.readFileSync(path.join(distDir, rel)));
  }
  const cacheName = `fx-cg50-${hasher.digest('hex').substring(0, 12)}`;
  const precacheUrls = JSON.stringify(['./', ...files.map(f => `./${f}`)]);

  const swContent = swTemplate
    .replace('__CACHE_NAME__', cacheName)
    .replace('__PRECACHE_URLS__', precacheUrls);

  fs.writeFileSync(path.join(distDir, 'sw.js'), swContent);
  fs.writeFileSync(path.join(distDir, '.nojekyll'), '');
  console.log(`Build complete (${files.length} assets, cache=${cacheName}).`);
}

function serve() {
  const server = http.createServer((req, res) => {
    let filePath = path.join(distDir, req.url === '/' ? 'index.html' : req.url);
    const extname = path.extname(filePath);
    let contentType = 'text/html';
    switch (extname) {
      case '.js':
        contentType = 'text/javascript';
        break;
      case '.css':
        contentType = 'text/css';
        break;
      case '.json':
        contentType = 'application/json';
        break;
      case '.wasm':
        contentType = 'application/wasm';
        break;
      case '.png':
        contentType = 'image/png';
        break;
    }

    fs.readFile(filePath, (err, content) => {
      if (err) {
        if (err.code === 'ENOENT') {
          res.writeHead(404);
          res.end('File not found');
        } else {
          res.writeHead(500);
          res.end(`Server error: ${err.code}`);
        }
      } else {
        res.writeHead(200, { 'Content-Type': contentType });
        res.end(content, 'utf-8');
      }
    });
  });

  server.listen(port, () => {
    console.log(`Server running at http://localhost:${port}/`);
  });
}

if (serveIndex !== -1) {
  serve();
} else {
  build();
}