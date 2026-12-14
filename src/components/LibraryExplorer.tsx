import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import {
  Aperture,
  FolderSearch,
  FolderTree,
  LayoutDashboard,
  Search,
  Tag,
  Tags,
  Trash2,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import type { KeywordReport } from "../types";
import { buildSessionTree, indexKeywordSessions } from "./libraryIndex";
import { SessionTree } from "./SessionTree";
import {
  DirectoryOverview,
  KeywordDetails,
  SessionDetails,
} from "./LibraryDetails";
import { PAGE_SIZE, Pagination } from "./Pagination";
import alpineDawn from "../assets/alpine-dawn.webp";
import styles from "./navigator.module.scss";

interface Props {
  report: KeywordReport;
  root: string | null;
  loading: boolean;
  busy: boolean;
  onClear: () => void;
}

export function LibraryExplorer({
  report,
  root,
  loading,
  busy,
  onClear,
}: Props) {
  const { t } = useTranslation();
  const [mode, setMode] = useState<"sessions" | "keywords">("sessions");
  const [overviewOpen, setOverviewOpen] = useState(true);
  const [keywordOrigin, setKeywordOrigin] = useState<{
    // A null path identifies the directory overview, even if the root is a session.
    sessionPath: string | null;
    mode: typeof mode;
    keywordQuery: string;
    keywordId?: string;
    trigger: HTMLButtonElement;
    scrollTop: number;
  }>();
  const [sessionQuery, setSessionQuery] = useState("");
  const [keywordQuery, setKeywordQuery] = useState("");
  const [sessionPath, setSessionPath] = useState<string>();
  const [keywordId, setKeywordId] = useState<string>();
  const sessionsMode = mode === "sessions";
  const hasLibrary = !!root || report.sessions.length > 0;
  const showOverview = overviewOpen && hasLibrary;
  const query = sessionsMode ? sessionQuery : keywordQuery;
  const sessionNeedle = sessionQuery.trim().toLowerCase();
  const keywordNeedle = keywordQuery.trim().toLowerCase();
  const sessions = useMemo(
    () =>
      sessionNeedle
        ? report.sessions.filter(
            (s) =>
              s.name.toLowerCase().includes(sessionNeedle) ||
              s.path.toLowerCase().includes(sessionNeedle),
          )
        : report.sessions,
    [report.sessions, sessionNeedle],
  );
  const keywords = useMemo(
    () =>
      keywordNeedle
        ? report.keywords.filter(
            (k) =>
              k.display_name.toLowerCase().includes(keywordNeedle) ||
              k.id.includes(keywordNeedle),
          )
        : report.keywords,
    [report.keywords, keywordNeedle],
  );
  const roots = useMemo(
    () => buildSessionTree(sessions, root),
    [sessions, root],
  );
  const matchesById = useMemo(
    () => indexKeywordSessions(report.sessions),
    [report.sessions],
  );
  const selectedPath = keywordOrigin?.sessionPath ?? sessionPath;
  const session = sessions.find((s) => s.path === selectedPath) ?? sessions[0];
  const keywordIndex = Math.max(
    0,
    keywords.findIndex((k) => k.id === keywordId),
  );
  const keyword = keywords[keywordIndex];
  const keywordPage = Math.floor(keywordIndex / PAGE_SIZE);
  const overviewVisible =
    showOverview && (!loading || report.sessions.length > 0);
  const usageVisible = overviewVisible || (sessionsMode && !!session);
  const canGoBack =
    !!keywordOrigin &&
    !usageVisible &&
    keyword?.id === keywordId &&
    (keywordOrigin.sessionPath === null ||
      keywordOrigin.sessionPath === session?.path);
  const directoryUsage =
    overviewVisible || (canGoBack && keywordOrigin.sessionPath === null);
  const keywordList = useRef<HTMLDivElement>(null);
  const sidebar = useRef<HTMLElement>(null);
  const usagePanel = useRef<HTMLElement>(null);
  const focusSelection = useRef(false);

  useLayoutEffect(() => {
    if (!usageVisible || !keywordOrigin || !usagePanel.current) return;
    usagePanel.current.scrollTop = keywordOrigin.scrollTop;
    keywordOrigin.trigger.focus({ preventScroll: true });
    setKeywordOrigin(undefined);
  }, [usageVisible, keywordOrigin]);

  useEffect(() => {
    const selectedButton = keywordList.current?.querySelector<HTMLElement>(
      '[aria-current="true"]',
    );
    if (focusSelection.current) {
      const selectedRow = sidebar.current?.querySelector<HTMLElement>(
        '[role="treeitem"][aria-selected="true"]',
      );
      (selectedButton ?? selectedRow)?.focus();
      focusSelection.current = false;
    }
    selectedButton?.scrollIntoView({ block: "nearest" });
  }, [mode, showOverview, keyword?.id, session?.path]);

  function browse(nextMode: typeof mode) {
    setMode(nextMode);
    setOverviewOpen(false);
    setKeywordOrigin(undefined);
  }

  function selectKeyword(id: string) {
    browse("keywords");
    setKeywordId(id);
  }

  function selectSession(path: string) {
    browse("sessions");
    setSessionPath(path);
  }

  function navigateKeywords(event: KeyboardEvent) {
    let next: number;
    switch (event.key) {
      case "ArrowDown":
        next = Math.min(keywordIndex + 1, keywords.length - 1);
        break;
      case "ArrowUp":
        next = Math.max(keywordIndex - 1, 0);
        break;
      case "Home":
        next = 0;
        break;
      case "End":
        next = keywords.length - 1;
        break;
      default:
        return;
    }
    event.preventDefault();
    if (showOverview || next !== keywordIndex) {
      focusSelection.current = true;
      selectKeyword(keywords[next].id);
    }
  }

  function openKeyword(id: string, trigger: HTMLButtonElement) {
    focusSelection.current = true;
    setKeywordQuery("");
    selectKeyword(id);
    if (usagePanel.current) {
      setKeywordOrigin({
        sessionPath: showOverview ? null : (session?.path ?? null),
        mode,
        keywordQuery,
        keywordId,
        trigger,
        scrollTop: usagePanel.current.scrollTop,
      });
    }
  }

  function returnToUsage() {
    if (!keywordOrigin) return;
    setMode(keywordOrigin.mode);
    setKeywordQuery(keywordOrigin.keywordQuery);
    setKeywordId(keywordOrigin.keywordId);
    setOverviewOpen(keywordOrigin.sessionPath === null);
    if (keywordOrigin.sessionPath !== null) {
      setSessionPath(keywordOrigin.sessionPath);
    }
  }

  function openOverview() {
    if (keywordOrigin?.sessionPath === null) returnToUsage();
    else {
      setKeywordOrigin(undefined);
      setOverviewOpen(true);
    }
  }

  function openSession(path: string) {
    focusSelection.current = true;
    setSessionQuery("");
    selectSession(path);
  }

  const searchLabel = t(
    sessionsMode ? "view.searchSessions" : "view.searchKeywords",
  );
  const resultCount = sessionsMode ? sessions.length : keywords.length;
  const needsDirectory = !root && !report.sessions.length && !query && !loading;
  const emptyMessage = t(
    loading
      ? "app.loading"
      : query.trim()
        ? "view.noMatches"
        : sessionsMode
          ? "session.empty"
          : "view.noKeywords",
  );
  return (
    <div className={styles.workspace} aria-busy={loading}>
      <aside
        ref={sidebar}
        className={styles.sidebar}
        aria-label={t("view.grouping")}
      >
        <nav className={styles.switcher} aria-label={t("view.grouping")}>
          <button
            aria-pressed={sessionsMode}
            onClick={() => browse("sessions")}
          >
            <FolderTree size={16} />
            {t("view.bySession")}
          </button>
          <button
            aria-pressed={!sessionsMode}
            onClick={() => browse("keywords")}
          >
            <Tags size={16} />
            {t("view.byKeyword")}
          </button>
        </nav>
        {hasLibrary && (
          <button
            className={styles.overview}
            aria-current={showOverview ? "page" : undefined}
            onClick={openOverview}
          >
            <LayoutDashboard size={16} aria-hidden />
            {t("overview.title")}
          </button>
        )}
        <div className={styles.navHeader}>
          <h2>{t(sessionsMode ? "session.tree" : "keyword.allKeywords")}</h2>
          <span>{resultCount.toLocaleString()}</span>
        </div>
        <label className={styles.search} title={searchLabel}>
          <Search size={15} aria-hidden />
          <input
            type="search"
            aria-label={searchLabel}
            placeholder={
              sessionsMode ? t("view.sessionPlaceholder") : searchLabel
            }
            value={query}
            onChange={(e) => {
              browse(mode);
              (sessionsMode ? setSessionQuery : setKeywordQuery)(e.target.value);
            }}
          />
        </label>
        <div className={styles.listArea}>
          {!resultCount ? (
            !needsDirectory && <p className={styles.navEmpty}>{emptyMessage}</p>
          ) : sessionsMode ? (
            <SessionTree
              key={sessionNeedle ? "search" : "browse"}
              roots={roots}
              selectedPath={showOverview ? undefined : session?.path}
              onSelect={selectSession}
            />
          ) : (
            <div
              ref={keywordList}
              className={styles.keywordList}
              aria-label={t("keyword.allKeywords")}
              role="group"
              onKeyDown={navigateKeywords}
            >
              {keywords
                .slice(keywordPage * PAGE_SIZE, (keywordPage + 1) * PAGE_SIZE)
                .map((term) => {
                  const count = matchesById.get(term.id)?.length ?? 0;
                  return (
                    <button
                      key={term.id}
                      aria-current={!showOverview && term.id === keyword?.id}
                      tabIndex={term.id === keyword?.id ? 0 : -1}
                      onClick={() => selectKeyword(term.id)}
                      className={styles.keywordButton}
                    >
                      <Tag size={14} aria-hidden />
                      <span>{term.display_name}</span>
                      <small
                        title={t("scan.totalSessions", { count })}
                        aria-label={t("scan.totalSessions", { count })}
                      >
                        {count}
                      </small>
                    </button>
                  );
                })}
            </div>
          )}
        </div>
        {!sessionsMode && (
          <Pagination
            count={keywords.length}
            page={keywordPage}
            onPage={(page) => selectKeyword(keywords[page * PAGE_SIZE].id)}
          />
        )}
        {hasLibrary && (
          <footer>
            <button className={styles.clear} disabled={busy} onClick={onClear}>
              <Trash2 size={14} />
              {t("app.clear")}
            </button>
          </footer>
        )}
      </aside>
      {!usageVisible && (
        <section
          key={sessionsMode ? "no-session" : `keyword:${keyword?.id}`}
          className={styles.detail}
          aria-label={t("view.detail")}
        >
          {!sessionsMode && keyword ? (
            <KeywordDetails
              keyword={keyword}
              matches={matchesById.get(keyword.id) ?? []}
              openSession={openSession}
              back={
                canGoBack
                  ? {
                      label: t(directoryUsage ? "overview.back" : "session.back"),
                      onClick: returnToUsage,
                    }
                  : undefined
              }
            />
          ) : (
            <div className={styles.empty}>
              {needsDirectory ? (
                <div className={styles.photoSleeve} aria-hidden="true">
                  <img src={alpineDawn} alt="" />
                  <span>
                    <Aperture size={19} />
                  </span>
                </div>
              ) : (
                <span className={styles.emptyIcon}>
                  <FolderSearch size={31} aria-hidden />
                </span>
              )}
              <h1>{needsDirectory ? t("view.welcome") : emptyMessage}</h1>
              {needsDirectory && <p>{t("view.noSessions")}</p>}
            </div>
          )}
        </section>
      )}
      {/* Keep the source table mounted so Back restores its page and focused row. */}
      {(usageVisible || canGoBack) && (
        <section
          key={directoryUsage ? "directory" : `session:${session?.path}`}
          ref={usagePanel}
          hidden={!usageVisible}
          className={styles.detail}
          aria-label={t(directoryUsage ? "overview.title" : "view.detail")}
        >
          {directoryUsage ? (
            <DirectoryOverview
              root={root}
              report={report}
              matchesById={matchesById}
              openKeyword={openKeyword}
            />
          ) : session ? (
            <SessionDetails session={session} openKeyword={openKeyword} />
          ) : null}
        </section>
      )}
    </div>
  );
}
