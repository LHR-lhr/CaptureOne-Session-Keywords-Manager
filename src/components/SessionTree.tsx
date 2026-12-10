import { useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import {
  ChevronDown,
  ChevronRight,
  Folder,
  FolderOpen,
  PanelsTopLeft,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import type { FolderNode } from "./libraryIndex";
import styles from "./navigator.module.scss";

interface TreeRow {
  node: FolderNode;
  depth: number;
  parent?: string;
}

function visibleRows(nodes: FolderNode[], collapsed: Set<string>): TreeRow[] {
  const rows: TreeRow[] = [];
  function visit(children: FolderNode[], depth: number, parent?: string) {
    for (const node of children) {
      rows.push({ node, depth, parent });
      if (!collapsed.has(node.key)) visit(node.children, depth + 1, node.key);
    }
  }
  visit(nodes, 0);
  return rows;
}

interface Props {
  roots: FolderNode[];
  selectedPath?: string;
  onSelect: (path: string) => void;
}

export function SessionTree({ roots, selectedPath, onSelect }: Props) {
  const { t } = useTranslation();
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set());
  const [focusKey, setFocusKey] = useState<string>();
  const tree = useRef<HTMLDivElement>(null);
  const rows = useMemo(() => visibleRows(roots, collapsed), [roots, collapsed]);
  useEffect(() => {
    tree.current
      ?.querySelector('[aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest" });
  }, [selectedPath]);
  const tabKey =
    rows.find((row) => row.node.key === focusKey)?.node.key ??
    rows.find((row) => row.node.session?.path === selectedPath)?.node.key ??
    rows[0]?.node.key;

  function toggle(key: string) {
    setCollapsed((previous) => {
      const next = new Set(previous);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }

  function activate(node: FolderNode) {
    if (node.session) onSelect(node.session.path);
    else toggle(node.key);
  }

  function keyDown(event: KeyboardEvent, index: number) {
    const { node, parent } = rows[index];
    let target = index;
    switch (event.key) {
      case "ArrowDown":
        target = Math.min(index + 1, rows.length - 1);
        break;
      case "ArrowUp":
        target = Math.max(0, index - 1);
        break;
      case "Home":
        target = 0;
        break;
      case "End":
        target = rows.length - 1;
        break;
      case "ArrowRight":
        if (node.children.length) {
          if (collapsed.has(node.key)) toggle(node.key);
          else target = index + 1;
        }
        break;
      case "ArrowLeft":
        if (node.children.length && !collapsed.has(node.key)) toggle(node.key);
        else if (parent)
          target = rows.findIndex((row) => row.node.key === parent);
        break;
      case "Enter":
      case " ":
        activate(node);
        break;
      default:
        return;
    }
    event.preventDefault();
    if (target !== index)
      tree.current
        ?.querySelectorAll<HTMLElement>('[role="treeitem"]')
        [target]?.focus();
  }

  return (
    <div
      ref={tree}
      role="tree"
      aria-label={t("session.tree")}
      className={styles.tree}
    >
      {rows.map(({ node, depth }, index) => {
        const hasChildren = node.children.length > 0;
        const open = hasChildren && !collapsed.has(node.key);
        const selected = !!node.session && node.session.path === selectedPath;
        const Icon = node.session ? PanelsTopLeft : open ? FolderOpen : Folder;
        return (
          <div
            key={node.key}
            role="treeitem"
            aria-level={depth + 1}
            aria-expanded={hasChildren ? open : undefined}
            aria-selected={node.session ? selected : undefined}
            tabIndex={node.key === tabKey ? 0 : -1}
            title={node.session?.path ?? node.label}
            className={styles.treeRow}
            style={{ paddingInlineStart: 6 + depth * 14 }}
            onFocus={() => setFocusKey(node.key)}
            onKeyDown={(event) => keyDown(event, index)}
            onClick={() => activate(node)}
          >
            <span
              className={styles.twisty}
              aria-hidden
              onClick={
                hasChildren
                  ? (event) => {
                      event.stopPropagation();
                      event.currentTarget.parentElement?.focus();
                      toggle(node.key);
                    }
                  : undefined
              }
            >
              {hasChildren &&
                (open ? <ChevronDown size={14} /> : <ChevronRight size={14} />)}
            </span>
            <Icon size={16} aria-hidden className={styles.nodeIcon} />
            <span className={styles.nodeLabel}>
              {node.label}
              {node.session && node.session.name !== node.label && (
                <small>{node.session.name}</small>
              )}
            </span>
            {node.session && (
              <span
                className={styles.count}
                aria-label={t("scan.totalKeywords", {
                  count: node.session.keywords.length,
                })}
              >
                {node.session.keywords.length}
              </span>
            )}
          </div>
        );
      })}
    </div>
  );
}
