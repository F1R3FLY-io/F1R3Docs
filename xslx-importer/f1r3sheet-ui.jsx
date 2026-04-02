import { useState, useCallback, useRef } from "react";

const PALETTE = {
  navy: "#1A1A2E",
  navyLight: "#232345",
  navyMid: "#2C2C50",
  sky: "#3FA9F5",
  skyDim: "#2D7AB8",
  yellow: "#F3D630",
  sage: "#8BB999",
  white: "#F0F0F5",
  dimText: "#8888AA",
  error: "#E84855",
  bg: "#121225",
};

const FONT = `'JetBrains Mono', 'Fira Code', 'SF Mono', monospace`;

// ── Simulated local spreadsheet engine ─────────────────────────────────
// In production this hits the Rust service → F1R3Node shard.
// Here we parse the xlsx client-side for a self-contained demo.

function colToIdx(col) {
  let idx = 0;
  for (const c of col.toUpperCase()) idx = idx * 26 + c.charCodeAt(0) - 64;
  return idx - 1;
}
function idxToCol(idx) {
  let s = "";
  idx++;
  while (idx > 0) {
    idx--;
    s = String.fromCharCode(65 + (idx % 26)) + s;
    idx = Math.floor(idx / 26);
  }
  return s;
}

// ── Components ─────────────────────────────────────────────────────────

function RhoLine({ text, indent = 0 }) {
  const keywords = /\b(new|in|for|match|contract|if|else|Nil|true|false)\b/g;
  const strings = /"[^"]*"/g;
  const channels = /@\{[^}]+\}/g;
  const nums = /\b\d+\b/g;

  let html = text
    .replace(/&/g, "&amp;").replace(/</g, "&lt;")
    .replace(channels, m => `<span style="color:${PALETTE.sky}">${m}</span>`)
    .replace(strings, m => `<span style="color:${PALETTE.sage}">${m}</span>`)
    .replace(keywords, m => `<span style="color:${PALETTE.yellow};font-weight:600">${m}</span>`)
    .replace(nums, m => `<span style="color:${PALETTE.sky}">${m}</span>`);

  return (
    <div style={{ paddingLeft: indent * 16, fontFamily: FONT, fontSize: 12, lineHeight: 1.7, color: PALETTE.dimText }}
      dangerouslySetInnerHTML={{ __html: html }} />
  );
}

function RhoBlock({ code, label }) {
  const lines = code.trim().split("\n");
  return (
    <div style={{ background: PALETTE.navy, borderRadius: 8, padding: "12px 16px", marginTop: 8, border: `1px solid ${PALETTE.navyMid}`, overflow: "auto" }}>
      {label && <div style={{ fontSize: 10, color: PALETTE.dimText, marginBottom: 6, textTransform: "uppercase", letterSpacing: 1.5, fontFamily: FONT }}>{label}</div>}
      {lines.map((l, i) => <RhoLine key={i} text={l} />)}
    </div>
  );
}

function CellGrid({ data, headers, highlightRow, highlightCol, highlightCell }) {
  if (!data || data.length === 0) return null;
  const maxCols = Math.max(...data.map(r => r.length), headers?.length || 0);
  return (
    <div style={{ overflow: "auto", maxHeight: 320, borderRadius: 8, border: `1px solid ${PALETTE.navyMid}` }}>
      <table style={{ borderCollapse: "collapse", width: "100%", fontFamily: FONT, fontSize: 12 }}>
        <thead>
          <tr>
            <th style={{ ...thStyle, background: PALETTE.navyMid, color: PALETTE.dimText, width: 40 }}>#</th>
            {Array.from({ length: maxCols }, (_, i) => (
              <th key={i} style={{
                ...thStyle,
                background: highlightCol === i ? PALETTE.skyDim : PALETTE.navyMid,
                color: highlightCol === i ? PALETTE.white : PALETTE.dimText,
              }}>
                {headers?.[i] || idxToCol(i)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {data.map((row, ri) => (
            <tr key={ri}>
              <td style={{
                ...tdStyle,
                background: highlightRow === ri ? PALETTE.skyDim : PALETTE.navy,
                color: highlightRow === ri ? PALETTE.white : PALETTE.dimText,
                fontWeight: 600, textAlign: "center",
              }}>{ri + 1}</td>
              {Array.from({ length: maxCols }, (_, ci) => {
                const isHL = highlightRow === ri || highlightCol === ci ||
                  (highlightCell && highlightCell[0] === ri && highlightCell[1] === ci);
                return (
                  <td key={ci} style={{
                    ...tdStyle,
                    background: isHL ? (highlightCell && highlightCell[0] === ri && highlightCell[1] === ci ? PALETTE.yellow : `${PALETTE.sky}22`) : "transparent",
                    color: highlightCell && highlightCell[0] === ri && highlightCell[1] === ci ? PALETTE.navy : PALETTE.white,
                    fontWeight: highlightCell && highlightCell[0] === ri && highlightCell[1] === ci ? 700 : 400,
                  }}>
                    {row[ci] ?? ""}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const thStyle = { padding: "6px 10px", textAlign: "left", fontSize: 11, position: "sticky", top: 0, zIndex: 1, borderBottom: `1px solid ${PALETTE.navyMid}` };
const tdStyle = { padding: "5px 10px", borderBottom: `1px solid ${PALETTE.navyMid}15`, whiteSpace: "nowrap" };

// ── Main App ───────────────────────────────────────────────────────────

export default function F1R3Sheet() {
  const [sheetData, setSheetData] = useState(null);
  const [sheetName, setSheetName] = useState("");
  const [queryType, setQueryType] = useState("cell");
  const [queryInput, setQueryInput] = useState("");
  const [result, setResult] = useState(null);
  const [rhoCode, setRhoCode] = useState("");
  const [highlight, setHighlight] = useState({});
  const [status, setStatus] = useState("idle");
  const [error, setError] = useState("");
  const fileRef = useRef();

  const handleUpload = useCallback((e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setError("");
    setStatus("parsing");
    setResult(null);
    setRhoCode("");
    setHighlight({});

    const name = file.name.replace(/\.xlsx?$/i, "");
    setSheetName(name);

    // Use SheetJS via CDN if available, otherwise demo data
    const reader = new FileReader();
    reader.onload = (evt) => {
      try {
        // Attempt to use SheetJS
        if (typeof XLSX !== "undefined") {
          const wb = XLSX.read(evt.target.result, { type: "array" });
          const ws = wb.Sheets[wb.SheetNames[0]];
          const json = XLSX.utils.sheet_to_json(ws, { header: 1, defval: "" });
          setSheetData(json);
        } else {
          // Fallback: generate demo data
          setSheetData(generateDemoData());
        }

        setStatus("uploaded");
        // Generate upload rholang
        setRhoCode(genUploadRho(name));
      } catch (err) {
        setError("Parse error: " + err.message);
        setStatus("idle");
      }
    };
    reader.readAsArrayBuffer(file);
  }, []);

  const handleQuery = useCallback(() => {
    if (!sheetData) return;
    setError("");
    const input = queryInput.trim().toUpperCase();

    try {
      if (queryType === "cell") {
        const match = input.match(/^([A-Z]+)(\d+)$/);
        if (!match) { setError("Enter a cell like A1, B3, AA12"); return; }
        const col = colToIdx(match[1]);
        const row = parseInt(match[2]) - 1;
        const val = sheetData[row]?.[col];
        setResult({ type: "cell", ref: input, value: val ?? "(empty)" });
        setHighlight({ highlightCell: [row, col] });
        setRhoCode(genCellRho(sheetName, row, col));
      } else if (queryType === "row") {
        const row = parseInt(input) - 1;
        if (isNaN(row) || row < 0) { setError("Enter a row number like 1, 2, 3"); return; }
        const rowData = sheetData[row];
        setResult({ type: "row", ref: input, data: rowData || [] });
        setHighlight({ highlightRow: row });
        setRhoCode(genRowRho(sheetName, row));
      } else if (queryType === "col") {
        const col = colToIdx(input);
        if (isNaN(col)) { setError("Enter a column letter like A, B, AA"); return; }
        const colData = sheetData.map(r => r[col] ?? "");
        setResult({ type: "col", ref: input, data: colData });
        setHighlight({ highlightCol: col });
        setRhoCode(genColRho(sheetName, col));
      }
    } catch (err) {
      setError(err.message);
    }
  }, [sheetData, queryType, queryInput, sheetName]);

  return (
    <div style={{ background: PALETTE.bg, minHeight: "100vh", color: PALETTE.white, fontFamily: `'DM Sans', system-ui, sans-serif`, padding: 0 }}>
      {/* Header */}
      <div style={{ background: `linear-gradient(135deg, ${PALETTE.navy} 0%, ${PALETTE.navyLight} 100%)`, padding: "28px 32px 20px", borderBottom: `2px solid ${PALETTE.sky}30` }}>
        <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
          <div style={{ width: 36, height: 36, background: `linear-gradient(135deg, ${PALETTE.sky}, ${PALETTE.yellow})`, borderRadius: 8, display: "flex", alignItems: "center", justifyContent: "center", fontSize: 18, fontWeight: 800, color: PALETTE.navy }}>⬡</div>
          <div>
            <h1 style={{ margin: 0, fontSize: 22, fontWeight: 700, letterSpacing: -0.5 }}>
              F1R3<span style={{ color: PALETTE.sky }}>Sheet</span>
            </h1>
            <div style={{ fontSize: 11, color: PALETTE.dimText, fontFamily: FONT, marginTop: 2 }}>
              xlsx → rholang → F1R3Node Shard
            </div>
          </div>
        </div>
      </div>

      <div style={{ padding: "24px 28px", maxWidth: 800 }}>
        {/* Upload Section */}
        <section style={{ marginBottom: 28 }}>
          <label style={sectionLabel}>① Upload Spreadsheet</label>
          <div style={{ display: "flex", gap: 12, alignItems: "center", marginTop: 8 }}>
            <button onClick={() => fileRef.current?.click()} style={{
              ...btnStyle,
              background: status === "uploaded" ? PALETTE.sage : PALETTE.sky,
              color: PALETTE.navy,
            }}>
              {status === "uploaded" ? `✓ ${sheetName}.xlsx` : "Choose .xlsx file"}
            </button>
            <input ref={fileRef} type="file" accept=".xlsx,.xls" style={{ display: "none" }} onChange={handleUpload} />
            {status === "uploaded" && (
              <span style={{ fontSize: 12, color: PALETTE.sage, fontFamily: FONT }}>
                {sheetData.length} rows × {Math.max(...sheetData.map(r => r.length))} cols
              </span>
            )}
          </div>

          {status === "uploaded" && rhoCode && !result && (
            <RhoBlock code={rhoCode} label="generated rholang — upload deploy" />
          )}
        </section>

        {/* Data Preview */}
        {sheetData && (
          <section style={{ marginBottom: 28 }}>
            <label style={sectionLabel}>② Data on Shard</label>
            <div style={{ marginTop: 8 }}>
              <CellGrid
                data={sheetData}
                highlightRow={highlight.highlightRow}
                highlightCol={highlight.highlightCol}
                highlightCell={highlight.highlightCell}
              />
            </div>
          </section>
        )}

        {/* Query Section */}
        {sheetData && (
          <section style={{ marginBottom: 28 }}>
            <label style={sectionLabel}>③ Query via Rholang</label>
            <div style={{ display: "flex", gap: 8, marginTop: 10, flexWrap: "wrap" }}>
              {["cell", "row", "col"].map(t => (
                <button key={t} onClick={() => { setQueryType(t); setResult(null); setHighlight({}); setRhoCode(""); setQueryInput(""); }}
                  style={{
                    ...chipStyle,
                    background: queryType === t ? PALETTE.sky : PALETTE.navyMid,
                    color: queryType === t ? PALETTE.navy : PALETTE.dimText,
                    fontWeight: queryType === t ? 700 : 400,
                  }}>
                  {t === "cell" ? "Cell" : t === "row" ? "Row" : "Column"}
                </button>
              ))}
            </div>

            <div style={{ display: "flex", gap: 10, marginTop: 12, alignItems: "center" }}>
              <input
                value={queryInput}
                onChange={e => setQueryInput(e.target.value)}
                onKeyDown={e => e.key === "Enter" && handleQuery()}
                placeholder={queryType === "cell" ? "e.g. B3" : queryType === "row" ? "e.g. 2" : "e.g. C"}
                style={inputStyle}
              />
              <button onClick={handleQuery} style={{ ...btnStyle, background: PALETTE.yellow, color: PALETTE.navy }}>
                Query
              </button>
            </div>

            {error && <div style={{ color: PALETTE.error, fontSize: 12, marginTop: 8, fontFamily: FONT }}>{error}</div>}
          </section>
        )}

        {/* Result */}
        {result && (
          <section style={{ marginBottom: 28 }}>
            <label style={sectionLabel}>④ Result</label>

            {result.type === "cell" && (
              <div style={{ ...resultCard }}>
                <span style={{ color: PALETTE.dimText, fontSize: 12 }}>Cell {result.ref}</span>
                <div style={{ fontSize: 24, fontWeight: 700, color: PALETTE.yellow, marginTop: 4 }}>
                  {String(result.value)}
                </div>
              </div>
            )}

            {result.type === "row" && (
              <div style={{ ...resultCard }}>
                <span style={{ color: PALETTE.dimText, fontSize: 12 }}>Row {result.ref} — {result.data.length} cells</span>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 6, marginTop: 8 }}>
                  {result.data.map((v, i) => (
                    <span key={i} style={{ background: PALETTE.navyMid, padding: "3px 8px", borderRadius: 4, fontSize: 12, fontFamily: FONT, color: PALETTE.white }}>
                      <span style={{ color: PALETTE.dimText }}>{idxToCol(i)}:</span> {String(v ?? "")}
                    </span>
                  ))}
                </div>
              </div>
            )}

            {result.type === "col" && (
              <div style={{ ...resultCard }}>
                <span style={{ color: PALETTE.dimText, fontSize: 12 }}>Column {result.ref} — {result.data.filter(v => v !== "").length} values</span>
                <div style={{ display: "flex", flexDirection: "column", gap: 3, marginTop: 8, maxHeight: 200, overflow: "auto" }}>
                  {result.data.map((v, i) => v !== "" ? (
                    <span key={i} style={{ fontSize: 12, fontFamily: FONT, color: PALETTE.white }}>
                      <span style={{ color: PALETTE.dimText, display: "inline-block", width: 28 }}>{i + 1}</span> {String(v)}
                    </span>
                  ) : null)}
                </div>
              </div>
            )}

            <RhoBlock code={rhoCode} label="deployed rholang query" />
          </section>
        )}
      </div>
    </div>
  );
}

// ── Styles ──────────────────────────────────────────────────────────────

const sectionLabel = { fontSize: 13, fontWeight: 600, color: PALETTE.sky, textTransform: "uppercase", letterSpacing: 1.2 };
const btnStyle = { padding: "8px 18px", border: "none", borderRadius: 6, fontSize: 13, fontWeight: 600, cursor: "pointer", fontFamily: "inherit" };
const chipStyle = { padding: "5px 14px", border: "none", borderRadius: 20, fontSize: 12, cursor: "pointer", fontFamily: FONT };
const inputStyle = { background: PALETTE.navy, border: `1px solid ${PALETTE.navyMid}`, borderRadius: 6, padding: "8px 14px", color: PALETTE.white, fontFamily: FONT, fontSize: 14, flex: 1, outline: "none" };
const resultCard = { background: PALETTE.navy, borderRadius: 8, padding: "14px 18px", marginTop: 10, border: `1px solid ${PALETTE.sky}30` };

// ── Rholang generators (mirrors Rust codegen) ──────────────────────────

function genUploadRho(name) {
  return `new ack in {
  @{"f1r3sheet:upload"}!("${name}",
    {"rows": N, "cols": M, "headers": {0: "A", 1: "B", ...}},
    {0: {0: "val", 1: 42, ...}, 1: {0: "val2", ...}, ...},
    *ack
  ) |
  for (@result <- ack) { Nil }
}`;
}

function genCellRho(name, row, col) {
  return `new ret in {
  @{"f1r3sheet:query:cell"}!("${name}", ${row}, ${col}, *ret) |
  for (@result <- ret) {
    @{"f1r3sheet:result"}!(result)
  }
}`;
}

function genRowRho(name, row) {
  return `new ret in {
  @{"f1r3sheet:query:row"}!("${name}", ${row}, *ret) |
  for (@result <- ret) {
    @{"f1r3sheet:result"}!(result)
  }
}`;
}

function genColRho(name, col) {
  return `new ret in {
  @{"f1r3sheet:query:col"}!("${name}", ${col}, *ret) |
  for (@result <- ret) {
    @{"f1r3sheet:result"}!(result)
  }
}`;
}

// ── Demo data fallback ─────────────────────────────────────────────────

function generateDemoData() {
  return [
    ["Name", "Department", "Salary", "Start Date", "Active"],
    ["Alice Chen", "Engineering", 142000, "2021-03-15", true],
    ["Bob Martinez", "Design", 118000, "2020-07-22", true],
    ["Carol Wu", "Engineering", 155000, "2019-11-01", true],
    ["David Kim", "Marketing", 98000, "2022-01-10", false],
    ["Eve Johnson", "Engineering", 167000, "2018-06-30", true],
    ["Frank Lee", "Operations", 105000, "2021-09-14", true],
    ["Grace Patel", "Design", 124000, "2020-02-28", true],
    ["Hiro Tanaka", "Engineering", 149000, "2019-08-05", true],
  ];
}
