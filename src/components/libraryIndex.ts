import type { SessionKeywords } from "../types";

export interface FolderNode {
  key: string;
  label: string;
  children: FolderNode[];
  session?: SessionKeywords;
}

interface Segment {
  key: string;
  label: string;
}

// Use the path's own syntax so a Windows snapshot also renders correctly on macOS.
function pathSegments(path: string): Segment[] {
  const windows = /^(?:[a-z]:[\\/]|\\\\|\/\/[^/])/i.test(path);
  let normalized = windows ? path.replace(/\\/g, "/") : path;
  if (windows)
    normalized = normalized
      .replace(/^\/\/\?\/UNC\//i, "//")
      .replace(/^\/\/\?\//, "");
  const anchor =
    normalized.match(/^(\/\/[^/]+\/[^/]+|[a-z]:\/|\/)/i)?.[0] ?? "";
  const labels = normalized.slice(anchor.length).split("/").filter(Boolean);
  const segments: Segment[] = [];
  let prefix = anchor;
  const key = () => (windows ? prefix.toLowerCase() : prefix);
  if (anchor) segments.push({ key: key(), label: anchor });
  for (const label of labels) {
    prefix =
      prefix && !prefix.endsWith("/") ? prefix + "/" + label : prefix + label;
    segments.push({ key: key(), label });
  }
  return segments;
}

export function directoryName(path: string) {
  const segments = pathSegments(path);
  return segments[segments.length - 1]?.label ?? path;
}

export function buildSessionTree(
  sessions: SessionKeywords[],
  root: string | null,
): FolderNode[] {
  const roots: FolderNode[] = [];
  const nodes = new Map<string, FolderNode>();
  const rootSegments = root ? pathSegments(root) : [];
  const rootIndex = rootSegments.length - 1;
  for (const session of sessions) {
    const segments = pathSegments(session.path);
    const insideRoot =
      rootIndex >= 0 &&
      segments[rootIndex]?.key === rootSegments[rootIndex].key;
    let children = roots;
    let node: FolderNode | undefined;
    for (const segment of segments.slice(insideRoot ? rootIndex : 0)) {
      node = nodes.get(segment.key);
      if (!node) {
        node = { ...segment, children: [] };
        children.push(node);
        nodes.set(segment.key, node);
      }
      children = node.children;
    }
    if (node) node.session = session;
  }

  const collator = new Intl.Collator(undefined, { numeric: true });
  function sort(nodes: FolderNode[]) {
    nodes.sort((a, b) => collator.compare(a.label, b.label));
    nodes.forEach((node) => sort(node.children));
  }
  sort(roots);
  return roots;
}

export interface SessionMatch {
  session: SessionKeywords;
  photoCount: number;
}

export function indexKeywordSessions(sessions: SessionKeywords[]) {
  const index = new Map<string, SessionMatch[]>();
  for (const session of sessions) {
    for (const keyword of session.keywords) {
      const match = { session, photoCount: keyword.photo_count };
      const matches = index.get(keyword.id);
      if (matches) matches.push(match);
      else index.set(keyword.id, [match]);
    }
  }
  return index;
}
