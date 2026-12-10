import assert from "node:assert/strict";
import test from "node:test";
import {
  buildSessionTree,
  indexKeywordSessions,
} from "../src/components/libraryIndex.ts";

const session = (path, keywords = []) => ({
  name: "Shared",
  path,
  tagged_photo_count: keywords.length ? 3 : 0,
  keywords,
});

test("a scanned root and an intermediate folder can both be sessions", () => {
  const root = session("/Photos");
  const parent = session("/Photos/2026");
  const nested = session("/Photos/2026/Shared");
  const other = session("/Photos/2025/Shared");
  const tree = buildSessionTree([nested, other, root, parent], root.path);
  assert.equal(tree.length, 1);
  assert.equal(tree[0].session, root);
  const [older, newer] = tree[0].children;
  assert.equal(older.children[0].session, other);
  assert.equal(newer.session, parent);
  assert.equal(newer.children[0].session, nested);
  assert.notEqual(older.children[0].key, newer.children[0].key);
});

test("drive and UNC roots match by entire path component, independent of the host OS", () => {
  const drive = session("d:\\Photos\\Campaign\\July");
  const [root] = buildSessionTree([drive], "\\\\?\\D:\\photos\\");
  assert.equal(root.label, "Photos");
  assert.equal(root.children[0].children[0].session, drive);

  const unc = session("\\\\?\\UNC\\Server\\Share\\Shoot");
  const [share] = buildSessionTree([unc], "\\\\server\\share");
  assert.equal(share.label.toLowerCase(), "//server/share");
  assert.equal(share.children[0].session, unc);

  const outside = session("/LibraryExtra/Shoot");
  assert.equal(buildSessionTree([outside], "/Library")[0].label, "/");
  const literal = session("/Photos/A\\B");
  assert.equal(
    buildSessionTree([literal], "/Photos")[0].children[0].label,
    "A\\B",
  );
});

test("keyword membership and per-session usage survive duplicate session names", () => {
  const term = { id: "forest", display_name: "Forest", photo_count: 3 };
  const first = session("/2024/Shared", [term]);
  const second = session("/2025/Shared", [{ ...term, photo_count: 1 }]);
  const empty = session("/2026/Shared");
  const index = indexKeywordSessions([first, second, empty]);
  assert.deepEqual(index.get("forest"), [
    { session: first, photoCount: 3 },
    { session: second, photoCount: 1 },
  ]);
  assert.equal(index.size, 1);
});
