import { Fragment, useState, type ReactNode } from "react";
import { Check, Copy } from "lucide-react";
import type { PaletteConfig } from "../data/gameLauncherData";

interface MarkdownRendererProps {
  content: string;
  palette: PaletteConfig;
}

function renderInline(text: string): ReactNode[] {
  const tokens = text.split(/(`[^`]+`|\*\*[^*]+\*\*|\*[^*]+\*)/g);
  return tokens.map((tok, i) => {
    if (tok.startsWith("`") && tok.endsWith("`") && tok.length >= 2) {
      return (
        <code
          key={i}
          className="px-1.5 py-0.5 rounded-md bg-[#2c2c2c] font-mono text-[13px] text-[#f5f5f5]"
        >
          {tok.slice(1, -1)}
        </code>
      );
    }
    if (tok.startsWith("**") && tok.endsWith("**") && tok.length >= 4) {
      return (
        <strong key={i} className="font-semibold text-white">
          {renderInline(tok.slice(2, -2))}
        </strong>
      );
    }
    if (tok.startsWith("*") && tok.endsWith("*") && tok.length >= 2) {
      return (
        <em key={i} className="italic text-[#e5e5e5]">
          {renderInline(tok.slice(1, -1))}
        </em>
      );
    }
    return <Fragment key={i}>{tok}</Fragment>;
  });
}

function CodeFenceBlock({ code, lang }: { code: string; lang: string }) {
  const [copied, setCopied] = useState(false);

  const handleCopy = () => {
    void navigator.clipboard?.writeText(code);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div className="my-6 rounded-[18px] bg-[#151517] overflow-hidden">
      <div className="flex items-center justify-between px-4 py-2.5 bg-[#1b1b1e] text-[11px] font-mono text-[#9a9a9a]">
        <span className="uppercase">{lang || "code"}</span>
        <button
          type="button"
          onClick={handleCopy}
          className="inline-flex items-center gap-1.5 text-[#c8c8c8] hover:text-white transition-colors"
        >
          {copied ? (
            <>
              <Check className="w-3.5 h-3.5" />
              <span>Copied</span>
            </>
          ) : (
            <>
              <Copy className="w-3.5 h-3.5" />
              <span>Copy</span>
            </>
          )}
        </button>
      </div>
      <pre className="p-4 sm:p-5 overflow-x-auto font-mono text-[13px] leading-relaxed text-[#ececec]">
        <code>{code}</code>
      </pre>
    </div>
  );
}

export function MarkdownRenderer({ content, palette }: MarkdownRendererProps) {
  const lines = content.replace(/\r\n/g, "\n").split("\n");
  const blocks: ReactNode[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    // Blank line
    if (!line.trim()) {
      i += 1;
      continue;
    }

    // Fenced code block
    if (line.trim().startsWith("```")) {
      const lang = line.trim().slice(3).trim();
      const codeLines: string[] = [];
      i += 1;
      while (i < lines.length && !lines[i].trim().startsWith("```")) {
        codeLines.push(lines[i]);
        i += 1;
      }
      i += 1;
      blocks.push(
        <CodeFenceBlock key={`code-${i}`} code={codeLines.join("\n")} lang={lang} />
      );
      continue;
    }

    // Horizontal rule
    if (/^---+$/.test(line.trim())) {
      blocks.push(<hr key={`hr-${i}`} className="my-8 border-white/[0.08]" />);
      i += 1;
      continue;
    }

    // Headings
    if (line.startsWith("## ")) {
      blocks.push(
        <h2
          key={`h2-${i}`}
          className="mt-10 mb-4 font-semibold text-[24px] sm:text-[30px] leading-[1.12] tracking-[-0.038em] text-[#f5f5f5]"
        >
          {renderInline(line.slice(3))}
        </h2>
      );
      i += 1;
      continue;
    }

    if (line.startsWith("### ")) {
      blocks.push(
        <h3
          key={`h3-${i}`}
          className="mt-7 mb-3 font-semibold text-[19px] sm:text-[21px] leading-[1.2] tracking-[-0.025em] text-[#f5f5f5]"
        >
          {renderInline(line.slice(4))}
        </h3>
      );
      i += 1;
      continue;
    }

    // Blockquote
    if (line.startsWith("> ")) {
      const quoteLines: string[] = [];
      while (i < lines.length && lines[i].startsWith("> ")) {
        quoteLines.push(lines[i].slice(2));
        i += 1;
      }
      blocks.push(
        <blockquote
          key={`quote-${i}`}
          className="my-6 rounded-[18px] bg-[#282828] px-5 py-4 text-[15px] leading-relaxed text-[#e4e4e4] border-l-[3px]"
          style={{ borderLeftColor: palette.accentHex }}
        >
          {renderInline(quoteLines.join(" "))}
        </blockquote>
      );
      continue;
    }

    // Markdown table
    if (line.trim().startsWith("|") && i + 1 < lines.length && lines[i + 1].includes("---")) {
      const parseRow = (row: string) =>
        row
          .trim()
          .replace(/^\|/, "")
          .replace(/\|$/, "")
          .split("|")
          .map((c) => c.trim());

      const headers = parseRow(line);
      i += 2; // skip header + separator
      const rows: string[][] = [];
      while (i < lines.length && lines[i].trim().startsWith("|")) {
        rows.push(parseRow(lines[i]));
        i += 1;
      }

      blocks.push(
        <div
          key={`table-${i}`}
          className="my-6 rounded-[20px] bg-[#262626] overflow-x-auto"
        >
          <table className="w-full text-left border-collapse text-sm">
            <thead>
              <tr className="bg-[#2e2e2e] text-[#f5f5f5]">
                {headers.map((h, hi) => (
                  <th key={hi} className="px-4 py-3 font-semibold text-xs uppercase tracking-wider">
                    {renderInline(h)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className="divide-y divide-white/[0.06]">
              {rows.map((r, ri) => (
                <tr key={ri} className="text-[#d6d6d6]">
                  {r.map((cell, ci) => (
                    <td key={ci} className="px-4 py-3 leading-relaxed">
                      {renderInline(cell)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
      continue;
    }

    // Unordered list
    if (line.startsWith("- ")) {
      const items: string[] = [];
      while (i < lines.length && lines[i].startsWith("- ")) {
        items.push(lines[i].slice(2));
        i += 1;
      }
      blocks.push(
        <ul key={`ul-${i}`} className="my-5 space-y-2.5">
          {items.map((item, idx) => (
            <li
              key={idx}
              className="flex items-start gap-3 text-[16px] leading-[1.64] text-[#dadada]"
            >
              <span
                className="w-1.5 h-1.5 rounded-full mt-[10px] shrink-0"
                style={{ backgroundColor: palette.accentHex }}
              />
              <span>{renderInline(item)}</span>
            </li>
          ))}
        </ul>
      );
      continue;
    }

    // Ordered list
    if (/^\d+\.\s/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s/.test(lines[i])) {
        items.push(lines[i].replace(/^\d+\.\s/, ""));
        i += 1;
      }
      blocks.push(
        <ol key={`ol-${i}`} className="my-5 space-y-3">
          {items.map((item, idx) => (
            <li
              key={idx}
              className="flex items-start gap-3 text-[16px] leading-[1.64] text-[#dadada]"
            >
              <span
                className="font-mono text-xs font-bold mt-[5px] shrink-0 w-5"
                style={{ color: palette.accentHex }}
              >
                {String(idx + 1).padStart(2, "0")}
              </span>
              <span>{renderInline(item)}</span>
            </li>
          ))}
        </ol>
      );
      continue;
    }

    // Paragraph
    const paraLines: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() !== "" &&
      !lines[i].startsWith("## ") &&
      !lines[i].startsWith("### ") &&
      !lines[i].startsWith("- ") &&
      !lines[i].startsWith("> ") &&
      !lines[i].trim().startsWith("```") &&
      !lines[i].trim().startsWith("|") &&
      !/^\d+\.\s/.test(lines[i])
    ) {
      paraLines.push(lines[i].trim());
      i += 1;
    }
    blocks.push(
      <p
        key={`p-${i}`}
        className="my-4 text-[16px] leading-[1.7] tracking-[-0.01em] text-[#d8d8d8]"
      >
        {renderInline(paraLines.join(" "))}
      </p>
    );
  }

  return <div>{blocks}</div>;
}
