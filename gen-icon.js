// Generates a 1024x1024 RGBA PNG app-icon source (no dependencies).
// Dark rounded background + purple disc + white play triangle.
const fs = require('fs');
const zlib = require('zlib');
const path = require('path');

const W = 1024, H = 1024;
const buf = Buffer.alloc(W * H * 4);

function set(x, y, r, g, b, a) {
  const i = (y * W + x) * 4;
  buf[i] = r; buf[i + 1] = g; buf[i + 2] = b; buf[i + 3] = a;
}

const cx = 512, cy = 512;
const discR = 410;
// play triangle (pointing right)
const tx0 = 430, tx1 = 700, ty0 = 360, ty1 = 664;

for (let y = 0; y < H; y++) {
  for (let x = 0; x < W; x++) {
    // rounded-square dark background
    const margin = 70, radius = 180;
    let bg = true;
    const inX = x >= margin && x < W - margin;
    const inY = y >= margin && y < H - margin;
    if (!inX || !inY) {
      // corners rounding
      const corners = [[margin + radius, margin + radius], [W - margin - radius, margin + radius],
                       [margin + radius, H - margin - radius], [W - margin - radius, H - margin - radius]];
      bg = false;
      if (inX || inY) bg = (inX && y >= margin && y < H - margin) || (inY && x >= margin && x < W - margin);
      for (const [ccx, ccy] of corners) {
        const dx = x - ccx, dy = y - ccy;
        if (dx * dx + dy * dy <= radius * radius &&
            ((x < ccx) === (ccx < cx)) && ((y < ccy) === (ccy < cy))) { bg = true; }
      }
    }
    if (!bg) { set(x, y, 0, 0, 0, 0); continue; }

    set(x, y, 0x14, 0x14, 0x1c, 0xff); // bg

    const dx = x - cx, dy = y - cy;
    if (dx * dx + dy * dy <= discR * discR) {
      set(x, y, 0xa2, 0x38, 0xff, 0xff); // purple disc
    }

    // play triangle test
    if (x >= tx0 && x <= tx1) {
      const t = (x - tx0) / (tx1 - tx0);
      const half = (1 - t) * (ty1 - ty0) / 2;
      if (y >= cy - half && y <= cy + half) set(x, y, 0xff, 0xff, 0xff, 0xff);
    }
  }
}

// Encode PNG
function chunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, 'ascii');
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])) >>> 0, 0);
  return Buffer.concat([len, typeBuf, data, crcBuf]);
}

const crcTable = (() => {
  const t = [];
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = (c & 1) ? (0xedb88320 ^ (c >>> 1)) : (c >>> 1);
    t[n] = c >>> 0;
  }
  return t;
})();
function crc32(b) {
  let c = 0xffffffff;
  for (let i = 0; i < b.length; i++) c = crcTable[(c ^ b[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(W, 0); ihdr.writeUInt32BE(H, 4);
ihdr[8] = 8; ihdr[9] = 6; ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;

const raw = Buffer.alloc(H * (1 + W * 4));
for (let y = 0; y < H; y++) {
  raw[y * (1 + W * 4)] = 0; // filter none
  buf.copy(raw, y * (1 + W * 4) + 1, y * W * 4, (y + 1) * W * 4);
}
const idat = zlib.deflateSync(raw, { level: 9 });

const png = Buffer.concat([sig, chunk('IHDR', ihdr), chunk('IDAT', idat), chunk('IEND', Buffer.alloc(0))]);
const out = path.join(__dirname, 'app-icon.png');
fs.writeFileSync(out, png);
console.log('wrote', out, png.length, 'bytes');
