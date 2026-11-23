// Chép Monaco (bản AMD min/vs) vào public/monaco/vs để trình duyệt tải từ chính site.
// Mặc định @monaco-editor/react lấy từ cdn.jsdelivr.net, nhưng CSP (script-src 'self') chặn
// và phòng thi có thể không có mạng. SqlEditor trỏ loader về /monaco/vs.
import { cpSync, existsSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const src = join(dirname(require.resolve('monaco-editor/package.json')), 'min', 'vs');
const dest = join(dirname(fileURLToPath(import.meta.url)), '..', 'public', 'monaco', 'vs');

if (!existsSync(src)) {
  console.error(`copy-monaco: không thấy ${src}`);
  process.exit(1);
}
rmSync(dest, { recursive: true, force: true });
cpSync(src, dest, { recursive: true });
console.log(`copy-monaco: ${src} -> ${dest}`);
