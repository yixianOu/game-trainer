import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

interface ProcessInfo {
  pid: number;
  name: string;
  cmdline: string;
}

interface FormattedResult {
  addr: string;
  value: string;
  value_raw: string;
  region: string;
}

const GAME_NAME = "MagicalPrincess";

function App() {
  const [pid, setPid] = useState<number | null>(null);
  const [connected, setConnected] = useState(false);
  const [valueType, setValueType] = useState("i32");
  const [scanValue, setScanValue] = useState("");
  const [results, setResults] = useState<FormattedResult[]>([]);
  const [resultCount, setResultCount] = useState(0);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [setValue, setSetValue] = useState("");
  const [freezeValue, setFreezeValue] = useState("");
  const [freezing, setFreezing] = useState(false);
  const [showProcDialog, setShowProcDialog] = useState(false);
  const [procList, setProcList] = useState<ProcessInfo[]>([]);
  const [procFilter, setProcFilter] = useState(GAME_NAME);
  const [statusMsg, setStatusMsg] = useState("");

  useEffect(() => {
    findAndConnect();
  }, []);

  const findAndConnect = async () => {
    setStatusMsg("Searching for game process...");
    try {
      const procs: ProcessInfo[] = await invoke("find_process", { name: GAME_NAME });
      if (procs.length > 0) {
        await connectTo(procs[0].pid);
      } else {
        setStatusMsg("Game not found. Click 'Select Process' to connect manually.");
      }
    } catch (e) {
      setStatusMsg(`Error: ${e}`);
    }
  };

  const connectTo = async (p: number) => {
    try {
      const msg: string = await invoke("open_process", { pid: p });
      setPid(p);
      setConnected(true);
      setStatusMsg(msg);
      await invoke("set_value_type", { vtype: valueType });
    } catch (e) {
      setStatusMsg(`Connection failed: ${e}`);
      setConnected(false);
    }
  };

  const handleScan = async () => {
    if (!scanValue) return;
    try {
      const count: number = await invoke("scan", { value: scanValue });
      setResultCount(count);
      setSelected(new Set());
      await refreshResults();
      setStatusMsg(`Scan found ${count} matches`);
    } catch (e) {
      setStatusMsg(`Scan error: ${e}`);
    }
  };

  const handleRefine = async () => {
    if (!scanValue) return;
    try {
      const count: number = await invoke("refine", { value: scanValue });
      setResultCount(count);
      setSelected(new Set());
      await refreshResults();
      setStatusMsg(`Refined to ${count} matches`);
    } catch (e) {
      setStatusMsg(`Refine error: ${e}`);
    }
  };

  const handleRefineOp = async (op: string) => {
    try {
      const count: number = await invoke(op);
      setResultCount(count);
      setSelected(new Set());
      await refreshResults();
      setStatusMsg(`${op} -> ${count} matches`);
    } catch (e) {
      setStatusMsg(`Error: ${e}`);
    }
  };

  const handleSetValue = async () => {
    if (!setValue) return;
    const indices = Array.from(selected);
    try {
      const msg: string = await invoke("set_values", { value: setValue, indices });
      setStatusMsg(msg);
      await refreshResults();
    } catch (e) {
      setStatusMsg(`Set error: ${e}`);
    }
  };

  const handleFreeze = async () => {
    if (!freezeValue) return;
    const indices = Array.from(selected);
    try {
      const msg: string = await invoke("freeze_start", { value: freezeValue, indices });
      setFreezing(true);
      setStatusMsg(msg);
    } catch (e) {
      setStatusMsg(`Freeze error: ${e}`);
    }
  };

  const handleUnfreeze = async () => {
    try {
      await invoke("freeze_stop");
      setFreezing(false);
      setStatusMsg("Freeze stopped");
    } catch (e) {
      setStatusMsg(`Error: ${e}`);
    }
  };

  const refreshResults = async () => {
    try {
      const r: FormattedResult[] = await invoke("get_results");
      setResults(r);
      const c: number = await invoke("get_result_count");
      setResultCount(c);
    } catch (_) {}
  };

  const handleTypeChange = async (t: string) => {
    setValueType(t);
    try {
      await invoke("set_value_type", { vtype: t });
    } catch (_) {}
  };

  const toggleSelect = (idx: number) => {
    const next = new Set(selected);
    if (next.has(idx)) next.delete(idx);
    else next.add(idx);
    setSelected(next);
  };

  const toggleSelectAll = () => {
    if (selected.size === results.length) {
      setSelected(new Set());
    } else {
      setSelected(new Set(results.map((_, i) => i)));
    }
  };

  const openProcDialog = async () => {
    try {
      const list: ProcessInfo[] = await invoke("list_processes");
      setProcList(list);
    } catch (e) {
      setProcList([]);
    }
    setShowProcDialog(true);
  };

  return (
    <>
      <div className="header">
        <h1>Magical Princess Trainer</h1>
        {pid && <span style={{ fontSize: 12, color: "var(--muted)" }}>PID: {pid}</span>}
        <button
          className="secondary"
          style={{ marginLeft: 8, fontSize: 11, padding: "3px 8px" }}
          onClick={openProcDialog}
        >
          Select Process
        </button>
        <span className={`status ${connected ? "connected" : "disconnected"}`}>
          {connected ? "Connected" : statusMsg || "Disconnected"}
        </span>
      </div>

      {connected && (
        <>
          <div className="controls">
            <label>Type:</label>
            <select value={valueType} onChange={(e) => handleTypeChange(e.target.value)}>
              <option value="i32">i32</option>
              <option value="i64">i64</option>
              <option value="f32">f32</option>
              <option value="f64">f64</option>
            </select>
            <label>Value:</label>
            <input
              value={scanValue}
              onChange={(e) => setScanValue(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && handleScan()}
              placeholder="e.g. 1000"
            />
            <button onClick={handleScan}>First Scan</button>
            <button onClick={handleRefine}>Next Scan</button>
            <div className="refine-group">
              <button className="secondary" onClick={() => handleRefineOp("scan_increased")}>
                + Increased
              </button>
              <button className="secondary" onClick={() => handleRefineOp("scan_decreased")}>
                - Decreased
              </button>
              <button className="secondary" onClick={() => handleRefineOp("scan_unchanged")}>
                = Unchanged
              </button>
            </div>
          </div>

          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th style={{ width: 30 }}>
                    <input type="checkbox" onChange={toggleSelectAll} checked={selected.size === results.length && results.length > 0} />
                  </th>
                  <th>Address</th>
                  <th>Value</th>
                  <th>Region</th>
                </tr>
              </thead>
              <tbody>
                {results.map((r, i) => (
                  <tr key={i} className={selected.has(i) ? "selected" : ""} onClick={() => toggleSelect(i)}>
                    <td>
                      <input type="checkbox" checked={selected.has(i)} onChange={() => toggleSelect(i)} />
                    </td>
                    <td>{r.addr}</td>
                    <td>{r.value}</td>
                    <td style={{ color: "var(--muted)" }}>{r.region || "(anonymous)"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="action-bar">
            <input
              value={setValue}
              onChange={(e) => setSetValue(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && handleSetValue()}
              placeholder="Set value..."
            />
            <button className="btn-set" onClick={handleSetValue}>Set</button>
            <input
              value={freezeValue}
              onChange={(e) => setFreezeValue(e.target.value)}
              placeholder="Freeze value..."
            />
            {!freezing ? (
              <button className="btn-freeze" onClick={handleFreeze}>Freeze</button>
            ) : (
              <button className="btn-unfreeze" onClick={handleUnfreeze}>Stop Freeze</button>
            )}
          </div>
        </>
      )}

      <div className="status-bar">
        <span>Results: {resultCount}</span>
        {selected.size > 0 && <span>Selected: {selected.size}</span>}
        {freezing && <span style={{ color: "var(--accent)" }}>FREEZING...</span>}
        <span style={{ marginLeft: "auto" }}>{statusMsg}</span>
      </div>

      {showProcDialog && (
        <>
          <div className="overlay" onClick={() => setShowProcDialog(false)} />
          <div className="process-dialog">
            <h3>Select Process</h3>
            <input
              value={procFilter}
              onChange={(e) => setProcFilter(e.target.value)}
              onKeyDown={async (e) => {
                if (e.key === "Enter") {
                  try {
                    const list: ProcessInfo[] = await invoke("find_process", { name: procFilter });
                    setProcList(list);
                  } catch (_) {}
                }
              }}
              placeholder="Filter by name..."
            />
            <div className="proc-list">
              {procList.slice(0, 200).map((p) => (
                <div
                  key={p.pid}
                  className="proc-item"
                  onClick={() => {
                    connectTo(p.pid);
                    setShowProcDialog(false);
                  }}
                >
                  <strong>{p.pid}</strong> {p.name}{" "}
                  <span style={{ color: "var(--muted)" }}>{p.cmdline}</span>
                </div>
              ))}
            </div>
            <div style={{ display: "flex", gap: 8 }}>
              <label>PID:</label>
              <input
                placeholder="Enter PID..."
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    const p = parseInt(e.currentTarget.value);
                    if (p) { connectTo(p); setShowProcDialog(false); }
                  }
                }}
              />
              <button onClick={() => setShowProcDialog(false)}>Close</button>
            </div>
          </div>
        </>
      )}
    </>
  );
}

export default App;
