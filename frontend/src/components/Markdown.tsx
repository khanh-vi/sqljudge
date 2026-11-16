import * as React from 'react';

/** Markdown tối giản cho đề bài: ###, danh sách, danh sách số, khối ```code```, `code` và **đậm**. */

function inline(text: string, keyBase: string): React.ReactNode[] {
  const out: React.ReactNode[] = [];
  const re = /(`[^`]+`|\*\*[^*]+\*\*)/g;
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text)) !== null) {
    if (m.index > last) out.push(text.slice(last, m.index));
    const tok = m[0];
    out.push(tok.startsWith('`')
      ? <code key={`${keyBase}-${m.index}`}>{tok.slice(1, -1)}</code>
      : <strong key={`${keyBase}-${m.index}`}>{tok.slice(2, -2)}</strong>);
    last = re.lastIndex;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

export function Markdown({ source }: { source: string }) {
  const lines = source.split('\n');
  const blocks: React.ReactNode[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i].trim();
    if (line.startsWith('```')) {
      const code: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trim().startsWith('```')) code.push(lines[i++]);
      i++;
      blocks.push(<pre key={`pre-${i}`}><code>{code.join('\n')}</code></pre>);
    } else if (/^#{1,6}\s/.test(line)) {
      blocks.push(<h3 key={`h-${i}`}>{inline(line.replace(/^#+\s*/, '').replace(/:$/, ''), `h-${i}`)}</h3>);
      i++;
    } else if (/^[-*]\s/.test(line)) {
      const items: React.ReactNode[] = [];
      while (i < lines.length && /^[-*]\s/.test(lines[i].trim())) {
        items.push(<li key={`li-${i}`}>{inline(lines[i].trim().slice(2), `li-${i}`)}</li>);
        i++;
      }
      blocks.push(<ul key={`ul-${i}`}>{items}</ul>);
    } else if (/^\d+\.\s/.test(line)) {
      const items: React.ReactNode[] = [];
      while (i < lines.length && /^\d+\.\s/.test(lines[i].trim())) {
        items.push(<li key={`oli-${i}`}>{inline(lines[i].trim().replace(/^\d+\.\s*/, ''), `oli-${i}`)}</li>);
        i++;
      }
      blocks.push(<ol key={`ol-${i}`}>{items}</ol>);
    } else if (line) {
      blocks.push(<p key={`p-${i}`}>{inline(line, `p-${i}`)}</p>);
      i++;
    } else {
      i++;
    }
  }
  return <div className="prose">{blocks}</div>;
}
