// Sinh dữ liệu đối chiếu cho bản Rust: npx tsx tests/gen-fd-fixtures.ts
import { writeFileSync } from 'node:fs';
import { FdSystem, checkAnswer, generateExercise, type FdExerciseKind } from '../src/lib/fd';

const kinds: FdExerciseKind[] = ['closure', 'keys', 'normal-form', 'minimal-cover'];
const out: unknown[] = [];
for (const kind of kinds) {
  for (let seed = 1; seed <= 150; seed++) {
    const ex = generateExercise(seed * 661, kind);
    const sys = new FdSystem(ex.attrs, ex.fds);
    const right =
      kind === 'closure' ? sys.closure(ex.target ?? []).result.join('')
      : kind === 'keys' ? sys.keys().keys.map((k) => k.join('')).join(', ')
      : kind === 'normal-form' ? sys.normalForm().form
      : sys.minimalCover().fds.map((f) => sys.formatFd(f)).join('; ');
    const answers = [right, 'A', '2NF', 'AB, C', 'A -> B; B --> C', ex.fds.map((f) => sys.formatFd(f)).join('\n')];
    out.push({
      kind,
      seed: seed * 661,
      attrs: ex.attrs.length,
      fds: ex.fds.map((f) => `${f.lhs.join('')}>${f.rhs.join('')}`),
      target: (ex.target ?? []).join(''),
      answers: answers.map((a) => [a, checkAnswer(ex, a).correct]),
    });
  }
}
writeFileSync('../backend/sqljudge-server/tests/fixtures/fd.json', JSON.stringify(out) + '\n');
console.log(out.length);
