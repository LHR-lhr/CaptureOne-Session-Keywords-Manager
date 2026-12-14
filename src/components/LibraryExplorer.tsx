import { useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import {
  Aperture,
  FolderSearch,
  FolderTree,
  Search,
  Tag,
  Tags,
  Trash2,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import type { KeywordReport } from "../types";
import { buildSessionTree, indexKeywordSessions } from "./libraryIndex";
import { SessionTree } from "./SessionTree";
import { KeywordDetails, SessionDetails } from "./LibraryDetails";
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
  const [sessionQuery, setSessionQuery] = useState("");
  const [keywordQuery, setKeywordQuery] = useState("");
  const [sessionPath, setSessionPath] = useState<string>();
  const [keywordId, setKeywordId] = useState<string>();
  const sessionsMode = mode === "sessions";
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
  const session = sessions.find((s) => s.path === sessionPath) ?? sessions[0];
  const keywordIndex = Math.max(
    0,
    keywords.findIndex((k) => k.id === keywordId),
  );
  const keyword = keywords[keywordIndex];
  const keywordPage = Math.floor(keywordIndex / PAGE_SIZE);
  const keywordList = useRef<HTMLDivElement>(null);
  const sidebar = useRef<HTMLElement>(null);
  const focusSelection = useRef(false);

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
  }, [mode, keyword?.id, session?.path]);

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
    if (next !== keywordIndex) {
      focusSelection.current = true;
      setKeywordId(keywords[next].id);
    }
  }

  function openKeyword(id: string) {
    focusSelection.current = true;
    setKeywordQuery("");
    setKeywordId(id);
    setMode("keywords");
  }

  function openSession(path: string) {
    focusSelection.current = true;
    setSessionQuery("");
    setSessionPath(path);
    setMode("sessions");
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
            onClick={() => setMode("sessions")}
          >
            <FolderTree size={16} />
            {t("view.bySession")}
          </button>
          <button
            aria-pressed={!sessionsMode}
            onClick={() => setMode("keywords")}
          >
            <Tags size={16} />
            {t("view.byKeyword")}
          </button>
        </nav>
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
            onChange={(e) =>
              (sessionsMode ? setSessionQuery : setKeywordQuery)(e.target.value)
            }
          />
        </label>
        <div className={styles.listArea}>
          {!resultCount ? (
            !needsDirectory && <p className={styles.navEmpty}>{emptyMessage}</p>
          ) : sessionsMode ? (
            <SessionTree
              key={sessionNeedle ? "search" : "browse"}
              roots={roots}
              selectedPath={session?.path}
              onSelect={setSessionPath}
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
                      aria-current={term.id === keyword?.id}
                      tabIndex={term.id === keyword?.id ? 0 : -1}
                      onClick={() => setKeywordId(term.id)}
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
            onPage={(page) => setKeywordId(keywords[page * PAGE_SIZE].id)}
          />
        )}
        {(root || report.sessions.length > 0) && (
          <footer>
            <button className={styles.clear} disabled={busy} onClick={onClear}>
              <Trash2 size={14} />
              {t("app.clear")}
            </button>
          </footer>
        )}
      </aside>
      <section
        key={
          sessionsMode
            ? (session?.path ?? "no-session")
            : (keyword?.id ?? "no-keyword")
        }
        className={styles.detail}
        aria-label={t("view.detail")}
      >
        {sessionsMode && session ? (
          <SessionDetails session={session} openKeyword={openKeyword} />
        ) : !sessionsMode && keyword ? (
          <KeywordDetails
            keyword={keyword}
            matches={matchesById.get(keyword.id) ?? []}
            openSession={openSession}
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
    </div>
  );
}
