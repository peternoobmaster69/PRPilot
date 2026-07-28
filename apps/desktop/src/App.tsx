import {
  AlertTriangle,
  ArrowUpRight,
  Check,
  ChevronRight,
  Code2,
  Copy,
  FileCode2,
  FileText,
  FlaskConical,
  FolderGit2,
  Gauge,
  GitBranch,
  GitCommitHorizontal,
  GitMerge,
  Github,
  History,
  LoaderCircle,
  Play,
  RefreshCw,
  RotateCcw,
  Save,
  Search,
  Settings,
  ShieldAlert,
  Sparkles,
  Square,
  TestTube2,
  X,
} from "lucide-react";
import { error as logError } from "@tauri-apps/plugin-log";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import { useEffect, useMemo, useState } from "react";
import * as api from "./lib/api";
import type {
  AnalysisResult,
  AnalysisHistoryItem,
  AppSettings,
  BranchInfo,
  FileDiff,
  Finding,
  PullRequestDraft,
  RepositoryInfo,
  Screen,
  Severity,
  TimelineCommit,
} from "./types";

const navigation: Array<{ id: Screen; label: string; icon: typeof Gauge }> = [
  { id: "overview", label: "Overview", icon: Gauge },
  { id: "risks", label: "Risks", icon: ShieldAlert },
  { id: "tests", label: "Tests", icon: FlaskConical },
  { id: "draft", label: "PR Draft", icon: FileText },
  { id: "branches", label: "Branches", icon: History },
  { id: "settings", label: "Settings", icon: Settings },
];

const defaultSettings: AppSettings = {
  aiEnabled: false,
  aiEndpoint: "https://api.openai.com/v1",
  aiModel: "gpt-5.6-terra",
  aiApiFormat: "responses",
  aiAuthScheme: "bearer",
  aiAuthHeader: "Authorization",
  aiAuthPrefix: "",
  githubTokenConfigured: false,
  aiKeyConfigured: false,
  shareDiffHunks: false,
};

const verdictLabel = {
  ready: "Ready",
  ready_with_notes: "Ready with notes",
  risky: "Risky",
  not_ready: "Not ready",
};

function App() {
  const [screen, setScreen] = useState<Screen>("overview");
  const [repo, setRepo] = useState<RepositoryInfo | null>(null);
  const [analysis, setAnalysis] = useState<AnalysisResult | null>(null);
  const [busy, setBusy] = useState<"loading" | "selecting" | "analyzing" | null>("loading");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [aiEnabled, setAiEnabled] = useState(false);

  useEffect(() => {
    if (api.isTauriRuntime()) {
      api.getSettings().then((settings) => setAiEnabled(settings.aiEnabled)).catch(() => undefined);
    }
    api
      .loadLatestAnalysis()
      .then((result) => {
        if (result) {
          setAnalysis(result);
          setRepo(result.repository);
        }
      })
      .catch(() => undefined)
      .finally(() => setBusy(null));
  }, []);

  const showNotice = (message: string) => {
    setNotice(message);
    window.setTimeout(() => setNotice(""), 2800);
  };

  const selectRepo = async () => {
    setError("");
    setBusy("selecting");
    try {
      const selected = await api.chooseRepository();
      if (selected) {
        setRepo(selected);
        setAnalysis(null);
      }
    } catch (caught) {
      setError(toMessage(caught));
    } finally {
      setBusy(null);
    }
  };

  const analyze = async () => {
    if (!repo) return;
    setBusy("analyzing");
    setError("");
    try {
      const result = await api.analyzeBranch(repo.id, repo.baseBranch);
      setAnalysis(result);
      setRepo(result.repository);
      setScreen("overview");
      showNotice("Branch analysis complete");
    } catch (caught) {
      setError(toMessage(caught));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark"><GitBranch size={19} /></span>
          <span><strong>PRPilot</strong><small>PR preflight</small></span>
        </div>
        <nav>
          {navigation.map(({ id, label, icon: Icon }) => (
            <button key={id} className={screen === id ? "active" : ""} onClick={() => setScreen(id)}>
              <Icon size={18} /><span>{label}</span>
              {id === "risks" && analysis && analysis.findings.length > 0 && (
                <em>{analysis.findings.length}</em>
              )}
            </button>
          ))}
        </nav>
        <div className={`privacy-note ${aiEnabled ? "ai-active" : ""}`}>
          {aiEnabled ? <Sparkles size={16} /> : <ShieldAlert size={16} />}
          <span>
            <strong>{aiEnabled ? "AI enabled" : "Local-first"}</strong>
            {aiEnabled
              ? "Approved analysis context may be sent to your configured AI provider."
              : "Your code stays on this device unless you enable AI."}
          </span>
        </div>
        <div className="version">PRPilot 0.1.0</div>
      </aside>

      <main className="workspace">
        <header className="topbar">
          <button className="repo-button" onClick={selectRepo} disabled={Boolean(busy)}>
            <FolderGit2 size={19} />
            <span>
              <strong>{repo?.name ?? "Select repository"}</strong>
              <small>{repo?.path ?? "Choose a local Git folder"}</small>
            </span>
            <ChevronRight size={16} />
          </button>
          {repo && (
            <div className="branch-chip">
              <GitBranch size={16} />
              <span><strong>{repo.currentBranch}</strong><small>{repo.ahead} ahead · {repo.behind} behind {repo.baseBranch}</small></span>
              {repo.hasUncommittedChanges && <i title="Uncommitted changes" />}
            </div>
          )}
          <button className="primary" onClick={analyze} disabled={!repo || Boolean(busy)}>
            {busy === "analyzing" ? <LoaderCircle className="spin" size={17} /> : <Sparkles size={17} />}
            {busy === "analyzing" ? "Analyzing…" : analysis ? "Re-analyze" : "Analyze branch"}
          </button>
        </header>

        {busy && busy !== "loading" && (
          <div className="banner activity" role="status" aria-live="polite">
            <LoaderCircle className="spin" size={17} />
            <span>
              <strong>{busy === "analyzing" ? "Analyzing branch" : "Opening repository selector"}</strong>
              <small>{busy === "analyzing"
                ? "Reading Git changes, evaluating risks, and generating the PR draft. AI-enabled analysis can take a little longer."
                : "Choose a local Git repository in the system dialog."}</small>
            </span>
          </div>
        )}
        {error && <div className="banner error"><AlertTriangle size={17} /><span>{error}</span><button onClick={() => setError("")}><X size={16} /></button></div>}
        {notice && <div className="toast"><Check size={16} />{notice}</div>}

        <div className="page">
          {busy === "loading" ? (
            <CenteredMessage icon={LoaderCircle} title="Loading workspace" detail="Restoring your latest local analysis…" spinning />
          ) : screen === "settings" ? (
            <SettingsScreen showNotice={showNotice} onAiEnabledChange={setAiEnabled} />
          ) : screen === "branches" && repo ? (
            <BranchExplorer
              repository={repo}
              onOpenAnalysis={(result) => {
                setAnalysis(result);
                setScreen("overview");
                showNotice("Historical analysis opened");
              }}
            />
          ) : !analysis ? (
            <Welcome onSelect={selectRepo} onAnalyze={analyze} repo={repo} busy={busy} />
          ) : (
            <>
              {screen === "overview" && <Overview analysis={analysis} onNavigate={setScreen} />}
              {screen === "risks" && <Risks analysis={analysis} />}
              {screen === "tests" && <Tests analysis={analysis} onChange={setAnalysis} showNotice={showNotice} />}
              {screen === "draft" && <Draft analysis={analysis} onChange={setAnalysis} showNotice={showNotice} />}
            </>
          )}
        </div>
      </main>
    </div>
  );
}

function BranchExplorer({
  repository,
  onOpenAnalysis,
}: {
  repository: RepositoryInfo;
  onOpenAnalysis: (analysis: AnalysisResult) => void;
}) {
  const [branches, setBranches] = useState<BranchInfo[]>([]);
  const [commits, setCommits] = useState<TimelineCommit[]>([]);
  const [history, setHistory] = useState<AnalysisHistoryItem[]>([]);
  const [selected, setSelected] = useState<BranchInfo | null>(null);
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState(true);
  const [opening, setOpening] = useState("");
  const [error, setError] = useState("");

  const load = async (branch?: BranchInfo | null) => {
    setLoading(true);
    setError("");
    try {
      const [branchItems, commitItems, analysisItems] = await Promise.all([
        api.listBranches(repository.id),
        api.getCommitTimeline(repository.id, branch?.fullName),
        api.listAnalysisHistory(repository.id, branch?.kind === "local" ? branch.name : undefined),
      ]);
      setBranches(branchItems);
      setCommits(commitItems);
      setHistory(analysisItems);
    } catch (caught) {
      setError(toMessage(caught));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    setSelected(null);
    void load(null);
  }, [repository.id]);

  const selectBranch = (branch: BranchInfo | null) => {
    setSelected(branch);
    void load(branch);
  };

  const openAnalysis = async (analysisId: string) => {
    setOpening(analysisId);
    try {
      onOpenAnalysis(await api.getAnalysis(analysisId));
    } catch (caught) {
      setError(toMessage(caught));
    } finally {
      setOpening("");
    }
  };

  const filteredBranches = branches.filter((branch) =>
    branch.name.toLowerCase().includes(query.trim().toLowerCase()),
  );
  const localCount = branches.filter((branch) => branch.kind === "local").length;
  const remoteCount = branches.length - localCount;

  return (
    <div>
      <section className="page-heading">
        <div>
          <p className="eyebrow">READ-ONLY REPOSITORY HISTORY</p>
          <h1>Branches & timeline</h1>
          <p>{localCount} local · {remoteCount} remote · {history.length} recorded analyses</p>
        </div>
        <button className="secondary" onClick={() => load(selected)} disabled={loading}>
          <RefreshCw size={15} className={loading ? "spin" : ""} />{loading ? "Refreshing…" : "Refresh"}
        </button>
      </section>
      {loading && <div className="operation-status compact" role="status"><LoaderCircle className="spin" size={16} /><span><strong>Refreshing branch history…</strong></span></div>}
      {error && <div className="inline-error"><AlertTriangle size={16} />{error}</div>}
      <div className="history-layout">
        <section className="branch-browser">
          <header>
            <div><h2>Branches</h2><span>{branches.length}</span></div>
            <label><Search size={14} /><input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Search branches" /></label>
          </header>
          <div className="branch-list">
            <button className={!selected ? "active" : ""} onClick={() => selectBranch(null)}>
              <span className="branch-symbol"><GitMerge size={16} /></span>
              <span><strong>All branches</strong><small>Combined repository graph</small></span>
            </button>
            {filteredBranches.map((branch) => (
              <button key={branch.fullName} className={selected?.fullName === branch.fullName ? "active" : ""} onClick={() => selectBranch(branch)}>
                <span className="branch-symbol"><GitBranch size={16} /></span>
                <span>
                  <strong>{branch.name}</strong>
                  <small>{branch.lastCommitSubject || "No commit subject"}</small>
                </span>
                <span className="branch-labels">
                  {branch.isCurrent && <em>current</em>}
                  {branch.isDefault && <em>base</em>}
                  <i>{branch.kind}</i>
                </span>
              </button>
            ))}
            {!loading && filteredBranches.length === 0 && <div className="branch-empty">No matching branches</div>}
          </div>
        </section>

        <div className="history-main">
          <Panel
            title={selected ? selected.name : "All branch commits"}
            subtitle={`${commits.length} most recent commits${selected?.upstream ? ` · tracks ${selected.upstream}` : ""}`}
          >
            {loading && commits.length === 0 ? (
              <CenteredMessage icon={LoaderCircle} title="Loading history" detail="Reading local Git references…" spinning />
            ) : commits.length === 0 ? (
              <EmptyLine text="No commits found for this selection." />
            ) : (
              <div className="commit-timeline">
                {commits.map((commit) => (
                  <article className="timeline-commit" key={commit.hash}>
                    <div className="timeline-rail"><span><GitCommitHorizontal size={13} /></span></div>
                    <div>
                      <div className="commit-heading"><strong>{commit.subject}</strong><code>{commit.shortHash}</code></div>
                      <div className="commit-meta"><span>{commit.author}</span><time>{formatDate(commit.committedAt)}</time>{commit.parentHashes.length > 1 && <em>merge</em>}</div>
                      {commit.references.length > 0 && <div className="ref-list">{commit.references.map((reference) => <span key={reference}>{reference}</span>)}</div>}
                    </div>
                  </article>
                ))}
              </div>
            )}
          </Panel>

          <Panel title="Analysis history" subtitle={selected?.kind === "local" ? `Saved scans for ${selected.name}` : "Saved scans across this repository"}>
            {history.length === 0 ? (
              <EmptyLine text="No saved analyses match this branch." />
            ) : (
              <div className="analysis-history">
                {history.map((item) => (
                  <article key={item.id}>
                    <div className={`history-score ${item.verdict}`}>{item.readinessScore}</div>
                    <div>
                      <div className="history-title"><strong>{item.branchName}</strong><span>{verdictLabel[item.verdict]}</span></div>
                      <small>{formatDate(item.createdAt)} · against {item.baseBranch}</small>
                      <div className="history-metrics">
                        <span>{item.changedFileCount} files</span>
                        <span>{item.changedSymbolCount} symbols</span>
                        <span>{item.findingCount} findings</span>
                        <span>{item.passedTestCount} passed</span>
                        {item.failedTestCount > 0 && <span className="failed">{item.failedTestCount} failed</span>}
                      </div>
                    </div>
                    <button className="secondary" onClick={() => openAnalysis(item.id)} disabled={Boolean(opening)}>
                      {opening === item.id ? <LoaderCircle className="spin" size={14} /> : <ArrowUpRight size={14} />}
                      {opening === item.id ? "Opening…" : "Open"}
                    </button>
                  </article>
                ))}
              </div>
            )}
          </Panel>
        </div>
      </div>
    </div>
  );
}

function Welcome({ onSelect, onAnalyze, repo, busy }: {
  onSelect: () => void;
  onAnalyze: () => void;
  repo: RepositoryInfo | null;
  busy: string | null;
}) {
  return (
    <section className="welcome">
      <div className="welcome-icon"><GitBranch size={32} /></div>
      <p className="eyebrow">LOCAL PR PREFLIGHT</p>
      <h1>Catch PR problems before your reviewer does.</h1>
      <p>Inspect the current branch, find explainable risks, run the right tests, and assemble a reviewer-ready pull request.</p>
      <div className="welcome-actions">
        {!repo ? (
          <button className="primary large" onClick={onSelect} disabled={Boolean(busy)}>
            <FolderGit2 size={19} />{busy === "selecting" ? "Opening…" : "Choose a repository"}
          </button>
        ) : (
          <button className="primary large" onClick={onAnalyze} disabled={Boolean(busy)}>
            {busy === "analyzing" ? <LoaderCircle className="spin" size={19} /> : <Sparkles size={19} />}
            {busy === "analyzing" ? "Analyzing branch…" : `Analyze ${repo.currentBranch}`}
          </button>
        )}
      </div>
      <div className="steps">
        <span><b>1</b>Select a Git repository</span>
        <span><b>2</b>Analyze branch changes</span>
        <span><b>3</b>Run tests & draft PR</span>
      </div>
    </section>
  );
}

function Overview({ analysis, onNavigate }: { analysis: AnalysisResult; onNavigate: (screen: Screen) => void }) {
  const blockers = analysis.findings.filter((item) => item.severity === "blocking" || item.severity === "high");
  const categoryCounts = useMemo(
    () => Object.entries(analysis.changedFiles.reduce<Record<string, number>>((all, file) => {
      all[file.category] = (all[file.category] ?? 0) + 1;
      return all;
    }, {})),
    [analysis.changedFiles],
  );

  return (
    <div className="dashboard">
      <section className="page-heading">
        <div><p className="eyebrow">BRANCH ANALYSIS</p><h1>{analysis.repository.currentBranch}</h1><p>Compared with {analysis.repository.baseBranch} · analyzed {formatDate(analysis.createdAt)}</p></div>
        <Verdict score={analysis.readinessScore} verdict={analysis.verdict} />
      </section>
      <div className="metrics">
        <Metric icon={FileCode2} label="Changed files" value={analysis.changedFiles.length} detail={`${analysis.changedSymbols.length} symbols`} />
        <Metric icon={ShieldAlert} label="Findings" value={analysis.findings.length} detail={`${blockers.length} high priority`} tone={blockers.length ? "danger" : "good"} />
        <Metric icon={TestTube2} label="Tests run" value={analysis.testRuns.length} detail={`${analysis.suggestedTests.length} suggested`} />
        <Metric icon={GitBranch} label="Commits" value={analysis.commits.length} detail={`${analysis.repository.ahead} ahead`} />
      </div>
      <div className="two-column">
        <Panel title="Top findings" action={<button className="text-button" onClick={() => onNavigate("risks")}>View all <ArrowUpRight size={14} /></button>}>
          {analysis.findings.length === 0 ? <EmptyLine text="No deterministic risks found." /> : analysis.findings.slice(0, 4).map((finding) => <FindingRow key={finding.id} finding={finding} />)}
        </Panel>
        <Panel title="Score breakdown">
          <div className="score-list">
            <div><span>Starting score</span><strong>100</strong></div>
            {analysis.scoreBreakdown.map((item, index) => <div key={`${item.label}-${index}`}><span>{item.label}</span><strong className="negative">{item.impact}</strong></div>)}
            <div className="score-total"><span>Readiness score</span><strong>{analysis.readinessScore}</strong></div>
          </div>
        </Panel>
      </div>
      <Panel title="Changed symbols" subtitle={`${analysis.changedSymbols.length} declarations, routes, and tests overlap changed lines`}>
        {analysis.changedSymbols.length === 0 ? (
          <EmptyLine text="No JavaScript or TypeScript symbols overlapped changed lines." />
        ) : (
          <div className="symbol-list">
            {analysis.changedSymbols.slice(0, 16).map((symbol, index) => (
              <div className="symbol-row" key={`${symbol.filePath}-${symbol.startLine}-${symbol.kind}-${index}`}>
                <span className={`symbol-kind ${symbol.kind}`}>{symbol.kind}</span>
                <span>
                  <strong>{symbol.name}</strong>
                  <small>{symbol.filePath}:{symbol.startLine}{symbol.endLine !== symbol.startLine ? `–${symbol.endLine}` : ""}</small>
                </span>
                {symbol.exported && <em>exported</em>}
              </div>
            ))}
            {analysis.changedSymbols.length > 16 && <div className="more-row">+ {analysis.changedSymbols.length - 16} more symbols</div>}
          </div>
        )}
      </Panel>
      <Panel title="Changed files" subtitle={`${analysis.changedFiles.length} files across ${categoryCounts.length} categories`}>
        <div className="category-pills">{categoryCounts.map(([name, count]) => <span key={name}>{name}<b>{count}</b></span>)}</div>
        <ChangedFiles analysis={analysis} />
      </Panel>
    </div>
  );
}

function ChangedFiles({ analysis }: { analysis: AnalysisResult }) {
  const [expanded, setExpanded] = useState<string | null>(null);
  const [loading, setLoading] = useState<string | null>(null);
  const [diffs, setDiffs] = useState<Record<string, FileDiff>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});

  useEffect(() => {
    setExpanded(null);
    setLoading(null);
    setDiffs({});
    setErrors({});
  }, [analysis.id]);

  const toggle = async (filePath: string, reload = false) => {
    if (expanded === filePath && !reload) {
      setExpanded(null);
      return;
    }
    setExpanded(filePath);
    if (diffs[filePath] && !reload) return;
    setLoading(filePath);
    setErrors((current) => ({ ...current, [filePath]: "" }));
    try {
      const diff = await api.getFileDiff(analysis.id, filePath);
      setDiffs((current) => ({ ...current, [filePath]: diff }));
    } catch (caught) {
      setErrors((current) => ({ ...current, [filePath]: toMessage(caught) }));
    } finally {
      setLoading((current) => current === filePath ? null : current);
    }
  };

  return (
    <div className="file-list">
      {analysis.changedFiles.map((file) => {
        const isExpanded = expanded === file.path;
        const diff = diffs[file.path];
        return (
          <article className={`file-entry ${isExpanded ? "expanded" : ""}`} key={file.path}>
            <button className="file-row" onClick={() => void toggle(file.path)} aria-expanded={isExpanded}>
              <ChevronRight className={isExpanded ? "rotated" : ""} size={15} />
              <Code2 size={16} />
              <span><strong>{file.path}</strong><small>{file.category} · {file.status}</small></span>
              <em className="added">+{file.additions}</em><em className="deleted">−{file.deletions}</em>
            </button>
            {isExpanded && (
              <div className="file-diff-shell">
                {loading === file.path && <div className="diff-message"><LoaderCircle className="spin" size={15} />Loading line-by-line changes…</div>}
                {errors[file.path] && <div className="diff-message error"><AlertTriangle size={15} />{errors[file.path]}<button onClick={() => void toggle(file.path, true)}>Retry</button></div>}
                {diff && diff.isBinary && <div className="diff-message">Binary files cannot be displayed line by line.</div>}
                {diff && !diff.isBinary && diff.lines.length === 0 && <div className="diff-message">No current patch is available for this file. The branch may have changed since this analysis.</div>}
                {diff && !diff.isBinary && diff.lines.length > 0 && (
                  <div className="file-diff" role="region" aria-label={`Line-by-line changes for ${file.path}`}>
                    {diff.lines.map((line, index) => (
                      <div className={`diff-line ${line.kind}`} key={`${line.kind}-${line.oldLine}-${line.newLine}-${index}`}>
                        <span className="line-number">{line.oldLine ?? ""}</span>
                        <span className="line-number">{line.newLine ?? ""}</span>
                        <span className="line-marker">{line.kind === "addition" ? "+" : line.kind === "deletion" ? "−" : " "}</span>
                        <code>{line.content || " "}</code>
                      </div>
                    ))}
                  </div>
                )}
                {diff?.truncated && <div className="diff-warning"><AlertTriangle size={14} />Showing the first 5,000 diff lines for performance.</div>}
              </div>
            )}
          </article>
        );
      })}
    </div>
  );
}

function Risks({ analysis }: { analysis: AnalysisResult }) {
  const [filter, setFilter] = useState<Severity | "all">("all");
  const findings = filter === "all" ? analysis.findings : analysis.findings.filter((item) => item.severity === filter);
  return (
    <div>
      <section className="page-heading">
        <div><p className="eyebrow">DETERMINISTIC RULES</p><h1>Risks & recommendations</h1><p>Every finding is backed by local evidence and an explainable scoring impact.</p></div>
        <Verdict score={analysis.readinessScore} verdict={analysis.verdict} compact />
      </section>
      <div className="filters">
        {(["all", "blocking", "high", "medium", "low"] as const).map((item) => (
          <button key={item} className={filter === item ? "active" : ""} onClick={() => setFilter(item)}>{item.replace("_", " ")}</button>
        ))}
      </div>
      <div className="finding-cards">
        {findings.length === 0 ? <Panel title="All clear"><EmptyLine text="No findings match this filter." /></Panel> : findings.map((finding) => (
          <article className="finding-card" key={finding.id}>
            <div className={`severity-icon ${finding.severity}`}><AlertTriangle size={19} /></div>
            <div className="finding-body">
              <div className="finding-title"><span className={`severity ${finding.severity}`}>{finding.severity}</span><span>{finding.category}</span><em>{finding.scoreImpact} points</em></div>
              <h2>{finding.title}</h2>
              <p>{finding.message}</p>
              <dl><div><dt>Evidence</dt><dd>{finding.evidence}</dd></div><div><dt>Recommended action</dt><dd>{finding.recommendation}</dd></div></dl>
              {finding.filePath && <code>{finding.filePath}</code>}
            </div>
          </article>
        ))}
      </div>
    </div>
  );
}

function Tests({ analysis, onChange, showNotice }: {
  analysis: AnalysisResult;
  onChange: (result: AnalysisResult) => void;
  showNotice: (message: string) => void;
}) {
  const [running, setRunning] = useState("");
  const [runError, setRunError] = useState("");
  const [expanded, setExpanded] = useState<string | null>(null);
  const execute = async (command: string) => {
    if (!window.confirm(`Run this command inside ${analysis.repository.path}?\n\n${command}`)) return;
    setRunning(command);
    setRunError("");
    try {
      const result = await api.runTest(analysis.id, command);
      onChange({ ...analysis, testRuns: [result, ...analysis.testRuns] });
      showNotice(result.status === "passed" ? "Command passed" : `Command ${result.status}`);
    } catch (caught) {
      setRunError(toMessage(caught));
    } finally {
      setRunning("");
    }
  };
  return (
    <div>
      <section className="page-heading"><div><p className="eyebrow">EXPLICIT EXECUTION</p><h1>Test commands</h1><p>Commands are detected from repository metadata. Nothing runs without your confirmation.</p></div></section>
      {running && <div className="operation-status" role="status" aria-live="polite"><LoaderCircle className="spin" size={18} /><span><strong>Running test command</strong><small>{running}</small></span></div>}
      {runError && <div className="inline-error"><AlertTriangle size={16} /><span>{runError}</span><button onClick={() => setRunError("")}><X size={15} /></button></div>}
      <Panel title="Suggested commands" subtitle={`${analysis.suggestedTests.length} detected from package scripts`}>
        <div className="command-list">
          {analysis.suggestedTests.length === 0 ? <EmptyLine text="No supported test scripts were detected." /> : analysis.suggestedTests.map((item) => (
            <div className="command-row" key={item.command}>
              <span className="command-icon"><Play size={16} /></span>
              <span><code>{item.command}</code><small>{item.label} · {item.source}</small></span>
              <button className="secondary" disabled={Boolean(running)} onClick={() => execute(item.command)}>
                {running === item.command ? <LoaderCircle className="spin" size={15} /> : <Play size={15} />}
                {running === item.command ? "Running" : "Run"}
              </button>
            </div>
          ))}
        </div>
        {running && <button className="danger-button" onClick={() => api.cancelTest()}><Square size={13} />Cancel running command</button>}
      </Panel>
      <Panel title="Run history" subtitle="Stored locally with this analysis">
        <div className="history-list">
          {analysis.testRuns.length === 0 ? <EmptyLine text="No commands have been run for this analysis." /> : analysis.testRuns.map((run) => (
            <div className="history-item" key={run.id}>
              <button onClick={() => setExpanded(expanded === run.id ? null : run.id)}>
                <span className={`status-dot ${run.status}`}>{run.status === "passed" ? <Check size={13} /> : <X size={13} />}</span>
                <span><code>{run.command}</code><small>{run.status} · {(run.durationMs / 1000).toFixed(1)}s · {formatDate(run.createdAt)}</small></span>
                <ChevronRight size={16} className={expanded === run.id ? "rotated" : ""} />
              </button>
              {expanded === run.id && <pre>{[run.stdout, run.stderr].filter(Boolean).join("\n") || "No output captured."}</pre>}
            </div>
          ))}
        </div>
      </Panel>
    </div>
  );
}

function Draft({ analysis, onChange, showNotice }: {
  analysis: AnalysisResult;
  onChange: (result: AnalysisResult) => void;
  showNotice: (message: string) => void;
}) {
  const [draft, setDraft] = useState<PullRequestDraft>(analysis.draft);
  const [saving, setSaving] = useState(false);
  const [regenerating, setRegenerating] = useState(false);
  const [preview, setPreview] = useState(false);
  const [creating, setCreating] = useState(false);
  const [createProgress, setCreateProgress] = useState<"linking" | "checking" | "pushing" | "creating">("checking");
  const [operationError, setOperationError] = useState("");
  const [template, setTemplate] = useState<DraftTemplate>("readiness");
  const [contextPreview, setContextPreview] = useState<string | null>(null);
  const [loadingContext, setLoadingContext] = useState(false);
  useEffect(() => setDraft(analysis.draft), [analysis.draft]);

  const persist = async () => {
    setSaving(true);
    setOperationError("");
    try {
      const saved = await api.saveDraft(analysis.id, draft.title, draft.body);
      setDraft(saved);
      onChange({ ...analysis, draft: saved });
      showNotice("Draft saved locally");
    } catch (caught) {
      setOperationError(toMessage(caught));
    } finally {
      setSaving(false);
    }
  };
  const regenerate = async () => {
    if (!window.confirm("Replace the current draft with a newly generated draft?")) return;
    setRegenerating(true);
    setOperationError("");
    try {
      let generated = await api.regenerateDraft(analysis.id);
      if (template !== "readiness") {
        generated = await api.saveDraft(
          analysis.id,
          generated.title,
          applyDraftTemplate(generated.body, template),
        );
      }
      setDraft(generated);
      onChange({ ...analysis, draft: generated });
      showNotice("Draft regenerated");
    } catch (caught) {
      setOperationError(toMessage(caught));
    } finally {
      setRegenerating(false);
    }
  };
  const copy = async () => {
    await navigator.clipboard.writeText(`# ${draft.title}\n\n${draft.body}`);
    showNotice("PR draft copied");
  };
  const changeTemplate = async (nextTemplate: DraftTemplate) => {
    if (nextTemplate === template) return;
    if (!window.confirm("Apply this template to the current draft body? Sections excluded by the template will be removed.")) return;
    setSaving(true);
    setOperationError("");
    try {
      const saved = await api.saveDraft(
        analysis.id,
        draft.title,
        applyDraftTemplate(draft.body, nextTemplate),
      );
      setTemplate(nextTemplate);
      setDraft(saved);
      onChange({ ...analysis, draft: saved });
      showNotice("PR template applied");
    } catch (caught) {
      setOperationError(toMessage(caught));
    } finally {
      setSaving(false);
    }
  };
  const toggleContextPreview = async () => {
    if (contextPreview !== null) {
      setContextPreview(null);
      return;
    }
    setLoadingContext(true);
    setOperationError("");
    try {
      setContextPreview(await api.getAiContextPreview(analysis.id));
    } catch (caught) {
      setOperationError(toMessage(caught));
    } finally {
      setLoadingContext(false);
    }
  };
  const create = async () => {
    if (!window.confirm("Create a draft pull request on GitHub? PRPilot will first check whether the current branch exists on origin.")) return;
    setCreating(true);
    setCreateProgress("checking");
    setOperationError("");
    try {
      let origin = await api.getOriginUrl(analysis.id);
      if (!origin) {
        const repository = window.prompt(
          "This local repository has no origin. Enter the GitHub repository as OWNER/REPOSITORY or paste its HTTPS URL:",
        );
        if (repository === null) {
          showNotice("GitHub linking cancelled");
          return;
        }
        if (!repository.trim()) {
          throw new Error("Enter a GitHub repository before continuing.");
        }
        const approved = window.confirm(
          `Link this local repository to '${repository.trim()}' as origin?\n\nPRPilot will verify access using the GitHub token in Settings and update this repository's local .git/config. The token will not be stored in the remote URL.`,
        );
        if (!approved) {
          showNotice("GitHub linking cancelled");
          return;
        }
        setCreateProgress("linking");
        origin = await api.linkGithubOrigin(analysis.id, repository.trim());
        showNotice(`Linked origin to ${origin}`);
        setCreateProgress("checking");
      }
      const exists = await api.remoteBranchExists(analysis.id);
      if (!exists) {
        const branch = analysis.repository.currentBranch;
        const approved = window.confirm(
          `Branch '${branch}' does not exist on origin.\n\nAllow PRPilot to run this non-force push using the GitHub token stored in Settings?\n\ngit push --set-upstream origin HEAD:refs/heads/${branch}`,
        );
        if (!approved) {
          showNotice("Branch push cancelled");
          return;
        }
        setCreateProgress("pushing");
        await api.pushCurrentBranch(analysis.id);
        showNotice(`Pushed ${branch} to origin`);
      }
      setCreateProgress("creating");
      const url = await api.createGithubPr({ analysisId: analysis.id, title: draft.title, body: draft.body, draft: true });
      showNotice("GitHub draft PR created");
      try {
        await api.openExternalUrl(url);
      } catch (caught) {
        setOperationError(`Pull request created at ${url}, but the browser could not be opened: ${toMessage(caught)}`);
      }
    } catch (caught) {
      setOperationError(toMessage(caught));
    } finally {
      setCreating(false);
    }
  };
  const createActivity = {
    linking: {
      title: "Linking repository to GitHub",
      detail: "Verifying token access and adding the HTTPS repository as origin…",
    },
    checking: {
      title: "Checking remote branch",
      detail: `Looking for ${analysis.repository.currentBranch} on origin…`,
    },
    pushing: {
      title: "Pushing branch to origin",
      detail: "Using the GitHub token from OS secure storage. PRPilot never force-pushes or stores the token in Git configuration.",
    },
    creating: {
      title: "Creating GitHub draft PR",
      detail: "Waiting for GitHub to confirm the pull request…",
    },
  }[createProgress];
  return (
    <div>
      <section className="page-heading">
        <div><p className="eyebrow">REVIEWER-READY OUTPUT</p><h1>Pull request draft</h1><p>Edit the locally generated template, preview it, then copy or create a GitHub draft PR.</p></div>
        <div className="heading-actions">
          <label className="template-picker"><select aria-label="PR draft template" value={template} onChange={(event) => void changeTemplate(event.target.value as DraftTemplate)} disabled={saving || regenerating || creating}><option value="readiness">Readiness report</option><option value="github">GitHub standard</option><option value="compact">Compact</option></select></label>
          <button className="secondary" onClick={toggleContextPreview} disabled={loadingContext || regenerating}>
            {loadingContext ? <LoaderCircle className="spin" size={15} /> : <Code2 size={15} />}
            {loadingContext ? "Loading context…" : contextPreview === null ? "Preview AI context" : "Hide AI context"}
          </button>
          <button className="secondary" onClick={regenerate} disabled={regenerating || saving || creating}>
            {regenerating ? <LoaderCircle className="spin" size={15} /> : <RotateCcw size={15} />}
            {regenerating ? "Regenerating…" : "Regenerate"}
          </button>
          <button className="primary" onClick={persist} disabled={saving || regenerating || creating}><Save size={15} />{saving ? "Saving…" : "Save"}</button>
        </div>
      </section>
      {regenerating && (
        <div className="operation-status" role="status" aria-live="polite">
          <LoaderCircle className="spin" size={18} />
          <span><strong>Generating your PR draft</strong><small>Building from local analysis and, when AI is enabled, waiting for the configured provider…</small></span>
        </div>
      )}
      {saving && <div className="operation-status compact" role="status"><LoaderCircle className="spin" size={16} /><span><strong>Saving draft locally…</strong></span></div>}
      {creating && <div className="operation-status" role="status" aria-live="polite"><LoaderCircle className="spin" size={18} /><span><strong>{createActivity.title}</strong><small>{createActivity.detail}</small></span></div>}
      {operationError && <div className="inline-error"><AlertTriangle size={16} /><span>{operationError}</span><button onClick={() => setOperationError("")}><X size={15} /></button></div>}
      {contextPreview !== null && (
        <Panel title="Exact AI context" subtitle="These are the fields and values sent to your configured provider. Credentials are never included.">
          <pre className="context-preview">{contextPreview}</pre>
        </Panel>
      )}
      <div className="draft-tabs"><button className={!preview ? "active" : ""} onClick={() => setPreview(false)}>Edit</button><button className={preview ? "active" : ""} onClick={() => setPreview(true)}>Preview</button></div>
      <Panel className="draft-panel">
        {!preview ? (
          <div className="draft-form">
            <label>Title<input value={draft.title} onChange={(event) => setDraft({ ...draft, title: event.target.value })} /></label>
            <label>Markdown body<textarea value={draft.body} onChange={(event) => setDraft({ ...draft, body: event.target.value })} spellCheck /></label>
          </div>
        ) : (
          <div className="markdown-preview"><h1>{draft.title}</h1><SimpleMarkdown value={draft.body} /></div>
        )}
      </Panel>
      <div className="draft-actions">
        <button className="secondary" onClick={copy} disabled={regenerating || saving || creating}><Copy size={16} />Copy markdown</button>
        <button className="github-button" onClick={create} disabled={creating || regenerating || saving}><Github size={17} />{creating ? createProgress === "linking" ? "Linking…" : createProgress === "pushing" ? "Pushing…" : "Creating…" : "Create draft PR"}<ArrowUpRight size={15} /></button>
      </div>
    </div>
  );
}

type DraftTemplate = "readiness" | "github" | "compact";

function applyDraftTemplate(body: string, template: DraftTemplate): string {
  if (template === "readiness") return body;
  const included = template === "github"
    ? new Set(["summary", "changes", "risks", "test evidence", "file inventory"])
    : new Set(["summary", "changes", "test evidence", "file inventory"]);
  const sections: string[] = [];
  let current: string[] = [];
  let include = false;
  for (const line of body.split(/\r?\n/)) {
    if (line.startsWith("## ")) {
      if (include && current.length > 0) sections.push(current.join("\n").trim());
      const heading = line.slice(3).trim().toLowerCase();
      include = included.has(heading);
      current = include ? [line] : [];
    } else if (include) {
      current.push(line);
    }
  }
  if (include && current.length > 0) sections.push(current.join("\n").trim());
  return `${sections.join("\n\n")}\n`;
}

function SettingsScreen({ showNotice, onAiEnabledChange }: {
  showNotice: (message: string) => void;
  onAiEnabledChange: (enabled: boolean) => void;
}) {
  const [settings, setSettings] = useState(defaultSettings);
  const [githubToken, setGithubToken] = useState("");
  const [aiKey, setAiKey] = useState("");
  const [saving, setSaving] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateStatus, setUpdateStatus] = useState<{ kind: "success" | "error" | "info"; message: string } | null>(null);
  const [status, setStatus] = useState<{ kind: "success" | "error" | "info"; message: string } | null>(
    api.isTauriRuntime() ? null : {
      kind: "error",
      message: "Settings require the desktop runtime. Start PRPilot with `npm run tauri:dev`.",
    },
  );
  useEffect(() => {
    if (!api.isTauriRuntime()) return;
    api.getSettings()
      .then((loaded) => {
        setSettings(loaded);
        setStatus(null);
      })
      .catch((caught) => setStatus({ kind: "error", message: `Could not load settings: ${toMessage(caught)}` }));
  }, []);
  const save = async () => {
    if (!api.isTauriRuntime()) {
      setStatus({ kind: "error", message: "Settings cannot be saved in browser-only mode. Run `npm run tauri:dev`." });
      return;
    }
    setSaving(true);
    setStatus({ kind: "info", message: "Saving settings…" });
    try {
      const saved = await api.saveSettings(settings, githubToken || undefined, aiKey || undefined);
      setSettings(saved);
      onAiEnabledChange(saved.aiEnabled);
      setGithubToken("");
      setAiKey("");
      setStatus({
        kind: "success",
        message: saved.aiAuthScheme === "none"
          ? "Settings saved. This provider does not require an API key."
          : saved.aiKeyConfigured
            ? "Settings and API key saved securely."
            : "Settings saved. Add an API key before enabling AI assistance.",
      });
      showNotice("Settings saved");
    } catch (caught) {
      setStatus({ kind: "error", message: `Could not save settings: ${toMessage(caught)}` });
    } finally {
      setSaving(false);
    }
  };
  const updateAuthScheme = (aiAuthScheme: AppSettings["aiAuthScheme"]) => {
    const header = aiAuthScheme === "custom"
      ? settings.aiAuthHeader || "Authorization"
      : aiAuthScheme === "apiKey"
        ? "api-key"
        : aiAuthScheme === "xApiKey"
          ? "x-api-key"
          : "Authorization";
    setSettings({ ...settings, aiAuthScheme, aiAuthHeader: header });
  };
  const keyStatus = settings.aiAuthScheme === "none"
    ? "Not required"
    : settings.aiKeyConfigured
      ? "Configured"
      : "Not configured";
  const checkForUpdates = async () => {
    if (!api.isTauriRuntime()) {
      setUpdateStatus({ kind: "error", message: "Updates can only be checked from the desktop app." });
      return;
    }
    setCheckingUpdate(true);
    setUpdateStatus({ kind: "info", message: "Checking for updates…" });
    try {
      const update = await check();
      if (!update) {
        setUpdateStatus({ kind: "success", message: "PRPilot is up to date." });
        return;
      }
      const accepted = window.confirm(
        `PRPilot ${update.version} is available.${update.body ? `\n\n${update.body}` : ""}\n\nDownload and install it now?`,
      );
      if (!accepted) {
        setUpdateStatus({ kind: "info", message: `Version ${update.version} is available when you are ready.` });
        return;
      }
      let downloaded = 0;
      let total: number | undefined;
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength;
          setUpdateStatus({ kind: "info", message: `Downloading PRPilot ${update.version}…` });
        } else if (event.event === "Progress") {
          downloaded += event.data.chunkLength;
          const progress = total ? ` ${Math.min(100, Math.round((downloaded / total) * 100))}%` : "";
          setUpdateStatus({ kind: "info", message: `Downloading PRPilot ${update.version}…${progress}` });
        } else {
          setUpdateStatus({ kind: "info", message: "Update installed. Restarting PRPilot…" });
        }
      });
      await relaunch();
    } catch (caught) {
      setUpdateStatus({ kind: "error", message: `Could not check for updates: ${toMessage(caught)}` });
    } finally {
      setCheckingUpdate(false);
    }
  };
  return (
    <div>
      <section className="page-heading"><div><p className="eyebrow">LOCAL PREFERENCES</p><h1>Settings</h1><p>Credentials use OS secure storage and are never written to the local analysis database.</p></div><button className="primary" onClick={save} disabled={saving || !api.isTauriRuntime()}><Save size={16} />{saving ? "Saving…" : "Save settings"}</button></section>
      {status && <div className={`settings-status ${status.kind}`} role="status">{status.message}</div>}
      <Panel title="GitHub" subtitle="Used to verify repositories, push approved branches, and create pull requests">
        <div className="settings-form">
          <label>Personal access token<span className={`connection ${settings.githubTokenConfigured ? "connected" : ""}`}>{settings.githubTokenConfigured ? "Configured" : "Not configured"}</span><input type="password" value={githubToken} onChange={(event) => setGithubToken(event.target.value)} placeholder={settings.githubTokenConfigured ? "Enter a new token to replace it" : "github_pat_…"} autoComplete="off" /></label>
          <p>Use a fine-grained token with pull-request write access to the selected repository.</p>
        </div>
      </Panel>
      <Panel title="AI assistance" subtitle="Optional; deterministic analysis and draft generation work without it">
        <div className="settings-form">
          <Toggle label="Enable AI-enhanced summaries" detail="Sends only the redacted context you approve." checked={settings.aiEnabled} onChange={(checked) => setSettings({ ...settings, aiEnabled: checked })} />
          <Toggle label="Include selected diff hunks" detail="Off by default. Secret-like values are still redacted locally." checked={settings.shareDiffHunks} onChange={(checked) => setSettings({ ...settings, shareDiffHunks: checked })} />
          <label>API format<select value={settings.aiApiFormat} onChange={(event) => setSettings({ ...settings, aiApiFormat: event.target.value as AppSettings["aiApiFormat"] })}><option value="responses">Responses API</option><option value="chatCompletions">Chat Completions compatible</option></select></label>
          <p>Choose Responses for OpenAI and compatible providers, or Chat Completions for providers that expose `/chat/completions`.</p>
          <label>API URL<input value={settings.aiEndpoint} onChange={(event) => setSettings({ ...settings, aiEndpoint: event.target.value })} placeholder="https://api.example.com/v1" /></label>
          <p>A base URL ending in `/v1` gets the selected API path automatically. Any other URL is used exactly as entered.</p>
          <label>Model<input value={settings.aiModel} onChange={(event) => setSettings({ ...settings, aiModel: event.target.value })} /></label>
          <label>Authentication<select value={settings.aiAuthScheme} onChange={(event) => updateAuthScheme(event.target.value as AppSettings["aiAuthScheme"])}><option value="bearer">Authorization: Bearer</option><option value="apiKey">api-key header</option><option value="xApiKey">x-api-key header</option><option value="custom">Custom header</option><option value="none">No authentication</option></select></label>
          {settings.aiAuthScheme === "custom" && <label>Custom key header<input value={settings.aiAuthHeader} onChange={(event) => setSettings({ ...settings, aiAuthHeader: event.target.value })} placeholder="Authorization" /></label>}
          {settings.aiAuthScheme === "custom" && <label>Key value prefix (optional)<input value={settings.aiAuthPrefix} onChange={(event) => setSettings({ ...settings, aiAuthPrefix: event.target.value })} placeholder="Example: Token " /></label>}
          <label>API key<span className={`connection ${settings.aiKeyConfigured || settings.aiAuthScheme === "none" ? "connected" : ""}`}>{keyStatus}</span><input type="password" value={aiKey} onChange={(event) => setAiKey(event.target.value)} placeholder={settings.aiKeyConfigured ? "Enter a new key to replace it" : "Enter the provider API key"} autoComplete="off" disabled={settings.aiAuthScheme === "none"} /></label>
        </div>
      </Panel>
      <Panel title="Privacy boundaries">
        <ul className="privacy-list"><li><Check size={15} />Full source files and environment values are never sent.</li><li><Check size={15} />Ignored files, generated output, and common secret patterns are excluded.</li><li><Check size={15} />Test execution always requires an explicit click and confirmation.</li><li><Check size={15} />Linking an origin and pushing a missing branch each require explicit confirmation. The GitHub token stays in OS secure storage and is never written to Git configuration.</li></ul>
      </Panel>
      <Panel
        title="Updates"
        subtitle="Release builds verify signed updates before installing them"
        action={<button className="secondary" onClick={checkForUpdates} disabled={checkingUpdate || !api.isTauriRuntime()}><RefreshCw className={checkingUpdate ? "spin" : ""} size={16} />{checkingUpdate ? "Checking…" : "Check for updates"}</button>}
      >
        {updateStatus
          ? <div className={`settings-status ${updateStatus.kind}`} role="status">{updateStatus.message}</div>
          : <p>Update checks use the signed release feed configured by the PRPilot publisher.</p>}
      </Panel>
    </div>
  );
}

function Metric({ icon: Icon, label, value, detail, tone = "" }: { icon: typeof Gauge; label: string; value: number; detail: string; tone?: string }) {
  return <div className={`metric ${tone}`}><span><Icon size={18} /></span><div><small>{label}</small><strong>{value}</strong><em>{detail}</em></div></div>;
}
function Panel({ title, subtitle, action, children, className = "" }: { title?: string; subtitle?: string; action?: React.ReactNode; children: React.ReactNode; className?: string }) {
  return <section className={`panel ${className}`}>{title && <header><div><h2>{title}</h2>{subtitle && <p>{subtitle}</p>}</div>{action}</header>}<div className="panel-content">{children}</div></section>;
}
function Verdict({ score, verdict, compact = false }: { score: number; verdict: AnalysisResult["verdict"]; compact?: boolean }) {
  return <div className={`verdict ${verdict} ${compact ? "compact" : ""}`}><div className="score-ring" style={{ "--score": `${score * 3.6}deg` } as React.CSSProperties}><span>{score}</span></div><span><strong>{verdictLabel[verdict]}</strong><small>Readiness score</small></span></div>;
}
function FindingRow({ finding }: { finding: Finding }) {
  return <div className="finding-row"><span className={`severity-icon ${finding.severity}`}><AlertTriangle size={16} /></span><span><strong>{finding.title}</strong><small>{finding.evidence}</small></span><em className={`severity ${finding.severity}`}>{finding.severity}</em></div>;
}
function EmptyLine({ text }: { text: string }) { return <div className="empty-line"><Check size={17} />{text}</div>; }
function CenteredMessage({ icon: Icon, title, detail, spinning }: { icon: typeof LoaderCircle; title: string; detail: string; spinning?: boolean }) {
  return <div className="centered"><Icon className={spinning ? "spin" : ""} size={28} /><h2>{title}</h2><p>{detail}</p></div>;
}
function Toggle({ label, detail, checked, onChange }: { label: string; detail: string; checked: boolean; onChange: (checked: boolean) => void }) {
  return <label className="toggle-row"><span><strong>{label}</strong><small>{detail}</small></span><input type="checkbox" checked={checked} onChange={(event) => onChange(event.target.checked)} /><i /></label>;
}
function SimpleMarkdown({ value }: { value: string }) {
  return <div>{value.split("\n").map((line, index) => {
    if (line.startsWith("## ")) return <h2 key={index}>{line.slice(3)}</h2>;
    if (line.startsWith("### ")) return <h3 key={index}>{line.slice(4)}</h3>;
    if (line.startsWith("- [x] ")) return <p className="checkline" key={index}><Check size={14} />{line.slice(6)}</p>;
    if (line.startsWith("- [ ] ")) return <p className="checkline" key={index}><Square size={13} />{line.slice(6)}</p>;
    if (line.startsWith("- ")) return <p className="bullet" key={index}>• {line.slice(2)}</p>;
    return line ? <p key={index}>{line}</p> : <br key={index} />;
  })}</div>;
}
function formatDate(value: string) { return new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" }).format(new Date(value)); }
function toMessage(error: unknown) {
  const message = error instanceof Error ? error.message : String(error);
  if (api.isTauriRuntime()) {
    void logError(`Operation failed: ${message}`).catch(() => undefined);
  }
  return message;
}

export default App;
