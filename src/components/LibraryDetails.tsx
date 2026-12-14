import { useRef, useState } from "react";
import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import {
  ArrowUpRight,
  ChevronLeft,
  FolderOpen,
  Images,
  Layers,
  LayoutDashboard,
  Tag,
  Tags,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import type { KeywordInfo, KeywordReport, SessionKeywords } from "../types";
import { directoryName, type SessionMatch } from "./libraryIndex";
import { Pagination, PAGE_SIZE } from "./Pagination";
import styles from "./details.module.scss";

interface BackAction {
  label: string;
  onClick: () => void;
}

function Heading({
  icon: Icon,
  label,
  name,
  path,
  back,
}: {
  icon: LucideIcon;
  label: string;
  name: string;
  path?: string;
  back?: BackAction;
}) {
  return (
    <header className={styles.heading}>
      <div className={styles.context}>
        {back && (
          <button
            type="button"
            className={styles.back}
            onClick={back.onClick}
            aria-label={back.label}
            title={back.label}
          >
            <ChevronLeft size={16} aria-hidden />
          </button>
        )}
        <Icon size={16} aria-hidden />
        {label}
      </div>
      <h1>{name}</h1>
      {path && <p className={styles.path}>{path}</p>}
    </header>
  );
}

function Metric({
  icon: Icon,
  label,
  value,
}: {
  icon: LucideIcon;
  label: string;
  value: number;
}) {
  return (
    <div className={styles.metric}>
      <span className={styles.metricIcon}>
        <Icon size={19} aria-hidden />
      </span>
      <div>
        <dt>{label}</dt>
        <dd>{value.toLocaleString()}</dd>
      </div>
    </div>
  );
}

function Results<T>({
  title,
  items,
  columns,
  renderRow,
}: {
  title: string;
  items: T[];
  columns: string[];
  renderRow: (item: T) => ReactNode;
}) {
  const { t } = useTranslation();
  const [requestedPage, setPage] = useState(0);
  const results = useRef<HTMLElement>(null);
  const page = Math.max(
    0,
    Math.min(requestedPage, Math.ceil(items.length / PAGE_SIZE) - 1),
  );
  return (
    <section className={styles.results} ref={results}>
      <h2>{title}</h2>
      {!items.length ? (
        <div className={styles.emptyTable}>
          <Tags size={22} aria-hidden />
          <p>{t("view.noKeywords")}</p>
        </div>
      ) : (
        <>
          <table aria-label={title}>
            <thead>
              <tr>
                {columns.map((label) => (
                  <th key={label} scope="col">
                    {label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {items
                .slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE)
                .map(renderRow)}
            </tbody>
          </table>
          <Pagination
            page={page}
            count={items.length}
            onPage={(next) => {
              setPage(next);
              results.current?.scrollIntoView({ block: "start" });
            }}
          />
        </>
      )}
    </section>
  );
}

type OpenKeyword = (id: string, trigger: HTMLButtonElement) => void;

function KeywordUsage({
  keywords,
  taggedPhotos,
  matchesById,
  openKeyword,
}: {
  keywords: KeywordInfo[];
  taggedPhotos: number;
  matchesById?: Map<string, SessionMatch[]>;
  openKeyword: OpenKeyword;
}) {
  const { t, i18n } = useTranslation();
  const percent = new Intl.NumberFormat(i18n.language, {
    style: "percent",
    maximumFractionDigits: 1,
  });
  return (
    <Results
      title={t("session.terms")}
      items={keywords}
      columns={[
        t("keyword.name"),
        ...(matchesById ? [t("overview.sessions")] : []),
        t("keyword.photos"),
        t("session.taggedShare"),
      ]}
      renderRow={(term) => {
        const share = taggedPhotos ? term.photo_count / taggedPhotos : 0;
        return (
          <tr key={term.id}>
            <th scope="row">
              <button
                className={styles.link}
                onClick={(event) => openKeyword(term.id, event.currentTarget)}
              >
                <Tag size={14} aria-hidden />
                {term.display_name}
                <ArrowUpRight size={13} aria-hidden className={styles.arrow} />
              </button>
            </th>
            {matchesById && (
              <td>{(matchesById.get(term.id)?.length ?? 0).toLocaleString()}</td>
            )}
            <td>{term.photo_count.toLocaleString()}</td>
            <td>
              <span className={styles.coverage}>
                <span className={styles.track} aria-hidden>
                  <i style={{ width: share * 100 + "%" }} />
                </span>
                <span className={styles.percentage}>{percent.format(share)}</span>
              </span>
            </td>
          </tr>
        );
      }}
    />
  );
}

export function DirectoryOverview({
  root,
  report,
  matchesById,
  openKeyword,
}: {
  root: string | null;
  report: KeywordReport;
  matchesById: Map<string, SessionMatch[]>;
  openKeyword: OpenKeyword;
}) {
  const { t } = useTranslation();
  // A photo with multiple keywords contributes only once to the denominator.
  const taggedPhotos = report.sessions.reduce(
    (total, session) => total + session.tagged_photo_count,
    0,
  );
  return (
    <>
      <Heading
        icon={LayoutDashboard}
        label={t("overview.title")}
        name={root ? directoryName(root) : t("session.allSessions")}
        path={root ?? undefined}
      />
      <dl className={styles.metrics}>
        <Metric
          icon={Layers}
          label={t("overview.sessions")}
          value={report.sessions.length}
        />
        <Metric
          icon={Tags}
          label={t("session.keywordCount")}
          value={report.keywords.length}
        />
        <Metric
          icon={Images}
          label={t("session.taggedPhotos")}
          value={taggedPhotos}
        />
      </dl>
      <KeywordUsage
        keywords={report.keywords}
        taggedPhotos={taggedPhotos}
        matchesById={matchesById}
        openKeyword={openKeyword}
      />
    </>
  );
}

export function SessionDetails({
  session,
  openKeyword,
}: {
  session: SessionKeywords;
  openKeyword: OpenKeyword;
}) {
  const { t } = useTranslation();
  return (
    <>
      <Heading
        icon={FolderOpen}
        label={t("session.overview")}
        name={session.name}
        path={session.path}
      />
      <dl className={styles.metrics}>
        <Metric
          icon={Tags}
          label={t("session.keywordCount")}
          value={session.keywords.length}
        />
        <Metric
          icon={Images}
          label={t("session.taggedPhotos")}
          value={session.tagged_photo_count}
        />
      </dl>
      <KeywordUsage
        keywords={session.keywords}
        taggedPhotos={session.tagged_photo_count}
        openKeyword={openKeyword}
      />
    </>
  );
}

export function KeywordDetails({
  keyword,
  matches,
  openSession,
  back,
}: {
  keyword: KeywordInfo;
  matches: SessionMatch[];
  openSession: (path: string) => void;
  back?: BackAction;
}) {
  const { t } = useTranslation();
  return (
    <>
      <Heading
        icon={Tag}
        label={t("keyword.overview")}
        name={keyword.display_name}
        back={back}
      />
      <dl className={styles.metrics}>
        <Metric
          icon={Layers}
          label={t("keyword.sessions")}
          value={matches.length}
        />
        <Metric
          icon={Images}
          label={t("keyword.photos")}
          value={keyword.photo_count}
        />
      </dl>
      <Results
        title={t("keyword.containing")}
        items={matches}
        columns={[t("session.name"), t("keyword.photos")]}
        renderRow={({ session, photoCount }) => (
          <tr key={session.path}>
            <th scope="row">
              <button
                className={styles.link}
                title={session.path}
                onClick={() => openSession(session.path)}
              >
                <FolderOpen size={15} aria-hidden />
                <span>
                  {session.name}
                  <small>{session.path}</small>
                </span>
                <ArrowUpRight size={13} aria-hidden className={styles.arrow} />
              </button>
            </th>
            <td>{photoCount.toLocaleString()}</td>
          </tr>
        )}
      />
    </>
  );
}
