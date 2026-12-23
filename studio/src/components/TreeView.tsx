import { useState, useEffect, useCallback, useRef, useMemo } from 'react';
import * as mcp from '../lib/mcp-client';
import { onGraphChanged, notifyGraphChanged, type GraphChange } from '../lib/graph-refresh';
import { useEngine } from '../hooks/useEngine';

interface TreeViewProps {
  onNodeSelect: (node: { id: string; label: string; uri: string } | null) => void;
  onMessage?: (msg: string) => void;
}

interface SparqlBinding {
  [key: string]: { type: string; value: string; lang?: string };
}

type LabelEntry = { value: string; lang?: string };
type LabelMap = Map<string, LabelEntry[]>;

type NodeType = 'Class' | 'ObjectProperty' | 'DatatypeProperty' | 'Individual';

interface TreeNode {
  id: string;
  label: string;
  uri: string;
  nodeType: NodeType;
  children: TreeNode[];
  childCount: number;
  depth: number;
  parentId?: string;
}

function parseSparqlResults(text: string): SparqlBinding[] {
  try {
    const parsed = JSON.parse(text);
    const rows: Record<string, unknown>[] = parsed?.results ?? [];
    return rows.map(row => {
      const binding: SparqlBinding = {};
      for (const [key, val] of Object.entries(row)) {
        if (val && typeof val === 'object' && 'value' in val) {
          const v = val as Record<string, string>;
          binding[key] = { type: v.type ?? 'literal', value: v.value ?? '', lang: v['xml:lang'] || undefined };
        } else {
          const s = String(val);
          if (s.startsWith('<') && s.endsWith('>')) {
            binding[key] = { type: 'uri', value: s.slice(1, -1) };
          } else {
            const m = s.match(/^"((?:[^"\\]|\\.)*)"(?:@([\w-]+))?(?:\^\^.*)?$/);
            binding[key] = { type: 'literal', value: m ? m[1].replace(/\\"/g, '"') : s, lang: m?.[2] || undefined };
          }
        }
      }
      return binding;
    });
  } catch {
    return [];
  }
}

function pickLabel(labels: LabelEntry[], preferred: string, fallbackUri: string): string {
  if (labels.length === 0) return shortUri(fallbackUri);
  const find = (tag: string) => labels.find(l => (l.lang ?? '') === tag);
  return find(preferred)?.value ?? find('en')?.value ?? labels.find(l => !l.lang)?.value ?? labels[0].value ?? shortUri(fallbackUri);
}

function addLabel(map: LabelMap, uri: string, entry: LabelEntry) {
  if (!entry.value) return;
  if (!map.has(uri)) map.set(uri, []);
  const arr = map.get(uri)!;
  if (!arr.some(e => e.value === entry.value && e.lang === entry.lang)) arr.push(entry);
}

function relabelTree(nodes: TreeNode[], lmap: LabelMap, lang: string): TreeNode[] {
  return nodes.map(n => {
    const children = relabelTree(n.children, lmap, lang);
    if (n.id.startsWith('__')) return { ...n, children };
    const labels = lmap.get(n.uri) ?? [];
    const label = labels.length > 0 ? pickLabel(labels, lang, n.uri) : n.label;
    return { ...n, label, children };
  });
}

function shortUri(uri: string): string {
  const hash = uri.lastIndexOf('#');
  if (hash >= 0) return uri.slice(hash + 1);
  const slash = uri.lastIndexOf('/');
  if (slash >= 0) return uri.slice(slash + 1);
  return uri;
}

const TYPE_COLORS: Record<NodeType, string> = {
  Class: '#89b4fa',
  ObjectProperty: '#a6e3a1',
  DatatypeProperty: '#f9e2af',
  Individual: '#fab387',
};

const QUERIES = {
  classes: `PREFIX owl: <http://www.w3.org/2002/07/owl#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
SELECT ?c ?label WHERE {
  { ?c a owl:Class } UNION { ?c a rdfs:Class }
  OPTIONAL { ?c rdfs:label ?label }
  FILTER(!isBlank(?c))
}`,
  subclass: `PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX owl: <http://www.w3.org/2002/07/owl#>
SELECT ?sub ?parent WHERE {
  ?sub rdfs:subClassOf ?parent .
  { ?sub a owl:Class } UNION { ?sub a rdfs:Class }
  FILTER(!isBlank(?sub) && !isBlank(?parent))
}`,
  objProps: `PREFIX owl: <http://www.w3.org/2002/07/owl#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>
SELECT ?p ?label ?parent WHERE {
  { ?p a owl:ObjectProperty } UNION { ?p a rdf:Property }
  OPTIONAL { ?p rdfs:label ?label }
  OPTIONAL { ?p rdfs:subPropertyOf ?parent . FILTER(!isBlank(?parent)) }
  FILTER(!isBlank(?p))
}`,
  dataProps: `PREFIX owl: <http://www.w3.org/2002/07/owl#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
SELECT ?p ?label WHERE {
  ?p a owl:DatatypeProperty .
  OPTIONAL { ?p rdfs:label ?label }
  FILTER(!isBlank(?p))
}`,
  individuals: `PREFIX owl: <http://www.w3.org/2002/07/owl#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
SELECT DISTINCT ?ind ?label ?type WHERE {
  ?ind a ?type . { ?type a owl:Class } UNION { ?type a rdfs:Class }
  OPTIONAL { ?ind rdfs:label ?label }
  FILTER(!isBlank(?ind) && ?type != owl:Class && ?type != rdfs:Class && ?type != owl:ObjectProperty && ?type != owl:DatatypeProperty && ?type != owl:AnnotationProperty && ?type != owl:NamedIndividual && ?type != <http://www.w3.org/1999/02/22-rdf-syntax-ns#Property> && ?type != rdfs:Datatype)
} LIMIT 500`,
};

function countDescendants(node: TreeNode): number {
  let count = node.children.length;
  for (const c of node.children) count += countDescendants(c);
  node.childCount = count;
  return count;
}

function matchesSearch(node: TreeNode, term: string): boolean {
  if (node.label.toLowerCase().includes(term) || node.id.toLowerCase().includes(term)) return true;
  return node.children.some(c => matchesSearch(c, term));
}

// Flatten visible nodes for virtualized rendering
interface FlatNode {
  node: TreeNode;
  indent: number;
  isExpanded: boolean;
  hasChildren: boolean;
  isLastChild: boolean;
  parentIsLast: boolean[]; // for each ancestor level, whether it was the last child
  ancestorPath: string[];  // labels from root to this node
  isDirectMatch: boolean;  // true if this node's own label/id matches the search term
}

function flattenTree(
  nodes: TreeNode[], expanded: Set<string>, searchTerm: string,
  indent: number, parentIsLast: boolean[], ancestorPath: string[]
): FlatNode[] {
  const result: FlatNode[] = [];
  for (let i = 0; i < nodes.length; i++) {
    const node = nodes[i];
    const visible = !searchTerm || matchesSearch(node, searchTerm);
    if (!visible) continue;
    const isExpanded = expanded.has(node.id);
    const isLastChild = i === nodes.length - 1;
    const path = [...ancestorPath, node.label];
    const isDirectMatch = !searchTerm || node.label.toLowerCase().includes(searchTerm) || node.id.toLowerCase().includes(searchTerm);
    result.push({ node, indent, isExpanded, hasChildren: node.children.length > 0, isLastChild, parentIsLast, ancestorPath: path, isDirectMatch });
    if (isExpanded) {
      const children = searchTerm
        ? node.children.filter(c => matchesSearch(c, searchTerm))
        : node.children;
      result.push(...flattenTree(children, expanded, searchTerm, indent + 1, [...parentIsLast, isLastChild], path));
    }
  }
  return result;
}

const ROW_HEIGHT = 26;
const OVERSCAN = 20;
const INDENT_W = 18;

export function TreeView({ onNodeSelect, onMessage }: TreeViewProps) {
  const { status, refreshStats } = useEngine();
  const [roots, setRoots] = useState<TreeNode[]>([]);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [searchTerm, setSearchTerm] = useState('');
  const [stats, setStats] = useState({ classes: 0, properties: 0, individuals: 0, depth: 0 });
  const [typeCounts, setTypeCounts] = useState<Map<NodeType, number>>(new Map());
  const [hiddenTypes, setHiddenTypes] = useState<Set<NodeType>>(new Set());
  const [breadcrumb, setBreadcrumb] = useState<string[]>([]);
  const [connections, setConnections] = useState<{ label: string; targetId: string; targetLabel: string }[]>([]);
  const [versionStack, setVersionStack] = useState<string[]>([]);
  const [undoInProgress, setUndoInProgress] = useState(false);
  // True from the moment a reload starts until its snapshot is on the stack.
  // In between, the top of the stack is the state BEFORE the newest edit, so an
  // Undo would take its target one version too far back and remove two edits.
  const [snapshotPending, setSnapshotPending] = useState(false);
  const pendingSnapshotsRef = useRef(0);
  const [langFilter, setLangFilter] = useState<string>('en');
  // `loadTree` is subscribed through `onGraphChanged` and re-runs after every
  // mutation, so it must not close over `langFilter`: with the value captured in
  // its dependency array it would rebuild every label at the mount-time locale
  // while the selected chip stayed highlighted, and the `[langFilter]` relabel
  // effect would not re-fire because the state had not changed. Reading through
  // a ref keeps the current locale available without making the reload depend on
  // it, which is what lets a language switch stay a relabel rather than a
  // re-query.
  const langFilterRef = useRef<string>('en');
  const [availableLangs, setAvailableLangs] = useState<string[]>([]);
  const scrollRef = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewHeight, setViewHeight] = useState(600);
  const versionCounterRef = useRef(0);
  // Set by Undo so the reload it triggers keeps the restored version on top of
  // the stack instead of saving a copy of it under a new label.
  const skipSnapshotRef = useRef(false);
  // True while the newest snapshot this view asked for holds the store as it
  // is. Reading the project file when the engine connects changes nothing, so
  // a reload for that reason ('load') saves a snapshot only while this is
  // false: before the first one, or after one failed. Each connect brings two
  // such reloads, on the connected status and at the notification `connect`
  // sends, and when each saved a snapshot of the same store, Undo was enabled
  // at start-up with nothing to undo (#537).
  const stackIsCurrentRef = useRef(false);

  // Node lookup for connections
  const nodeMapRef = useRef<Map<string, { label: string; uri: string; nodeType: NodeType }>>(new Map());
  const labelMapRef = useRef<LabelMap>(new Map());

  const loadTree = useCallback(async (change: GraphChange = 'edit') => {
    // Read and clear the flag up front, so a reload that fails cannot leave it
    // set and swallow the snapshot of a later edit.
    const skipSnapshot = skipSnapshotRef.current || (change === 'load' && stackIsCurrentRef.current);
    skipSnapshotRef.current = false;
    let snapshotSaved = false;
    if (!skipSnapshot) {
      stackIsCurrentRef.current = true;
      pendingSnapshotsRef.current++;
      setSnapshotPending(true);
    }
    try {
      const [classesText, subclassText, objPropsText, dataPropsText, individualsText] = await Promise.all([
        mcp.sparqlQuery(QUERIES.classes),
        mcp.sparqlQuery(QUERIES.subclass),
        mcp.sparqlQuery(QUERIES.objProps),
        mcp.sparqlQuery(QUERIES.dataProps),
        mcp.sparqlQuery(QUERIES.individuals),
      ]);

      // Pass 1: collect all label variants for every entity
      const lmap: LabelMap = new Map();
      const classBindings = parseSparqlResults(classesText);
      const objPropBindings = parseSparqlResults(objPropsText);
      const dataPropBindings = parseSparqlResults(dataPropsText);
      const individualBindings = parseSparqlResults(individualsText);

      for (const b of classBindings)    { if (b.c?.value && b.label?.value)   addLabel(lmap, b.c.value,   { value: b.label.value,    lang: b.label.lang }); }
      for (const b of objPropBindings)  { if (b.p?.value && b.label?.value)   addLabel(lmap, b.p.value,   { value: b.label.value,    lang: b.label.lang }); }
      for (const b of dataPropBindings) { if (b.p?.value && b.label?.value)   addLabel(lmap, b.p.value,   { value: b.label.value,    lang: b.label.lang }); }
      for (const b of individualBindings) { if (b.ind?.value && b.label?.value) addLabel(lmap, b.ind.value, { value: b.label.value,  lang: b.label.lang }); }

      labelMapRef.current = lmap;

      // Detect available languages
      const langSet = new Set<string>();
      for (const labels of lmap.values()) for (const l of labels) if (l.lang) langSet.add(l.lang);
      setAvailableLangs(Array.from(langSet).sort());

      const currentLang = langFilterRef.current;

      // Pass 2: build nodeMap with picked labels
      const nodeMap = new Map<string, { label: string; uri: string; nodeType: NodeType }>();
      const parentToChildren = new Map<string, Set<string>>();
      const hasParent = new Set<string>();

      const seenClasses = new Set<string>();
      for (const b of classBindings) {
        const uri = b.c?.value; if (!uri) continue;
        const id = shortUri(uri);
        seenClasses.add(uri);
        if (!nodeMap.has(id)) nodeMap.set(id, { label: pickLabel(lmap.get(uri) ?? [], currentLang, uri), uri, nodeType: 'Class' });
      }

      for (const b of parseSparqlResults(subclassText)) {
        const subUri = b.sub?.value, parentUri = b.parent?.value;
        if (!subUri || !parentUri) continue;
        const sid = shortUri(subUri), pid = shortUri(parentUri);
        if (!nodeMap.has(pid)) nodeMap.set(pid, { label: pickLabel(lmap.get(parentUri) ?? [], currentLang, parentUri), uri: parentUri, nodeType: 'Class' });
        if (!parentToChildren.has(pid)) parentToChildren.set(pid, new Set());
        parentToChildren.get(pid)!.add(sid);
        hasParent.add(sid);
      }

      const propParentToChildren = new Map<string, Set<string>>();
      const propHasParent = new Set<string>();
      for (const b of objPropBindings) {
        const uri = b.p?.value; if (!uri) continue;
        const id = shortUri(uri);
        if (!nodeMap.has(id)) nodeMap.set(id, { label: pickLabel(lmap.get(uri) ?? [], currentLang, uri), uri, nodeType: 'ObjectProperty' });
        if (b.parent?.value) {
          const pid = shortUri(b.parent.value);
          if (!propParentToChildren.has(pid)) propParentToChildren.set(pid, new Set());
          propParentToChildren.get(pid)!.add(id);
          propHasParent.add(id);
        }
      }

      for (const b of dataPropBindings) {
        const uri = b.p?.value; if (!uri) continue;
        const id = shortUri(uri);
        if (!nodeMap.has(id)) nodeMap.set(id, { label: pickLabel(lmap.get(uri) ?? [], currentLang, uri), uri, nodeType: 'DatatypeProperty' });
      }

      const indsByClass = new Map<string, string[]>();
      for (const b of individualBindings) {
        const uri = b.ind?.value, typeUri = b.type?.value;
        if (!uri || !typeUri) continue;
        const id = shortUri(uri), tid = shortUri(typeUri);
        if (!nodeMap.has(id)) nodeMap.set(id, { label: pickLabel(lmap.get(uri) ?? [], currentLang, uri), uri, nodeType: 'Individual' });
        if (!indsByClass.has(tid)) indsByClass.set(tid, []);
        indsByClass.get(tid)!.push(id);
      }

      nodeMapRef.current = nodeMap;

      const visited = new Set<string>();

      function buildClassTree(id: string, depth: number, pid?: string): TreeNode {
        visited.add(id);
        const data = nodeMap.get(id)!;
        const children: TreeNode[] = [];
        for (const cid of parentToChildren.get(id) ?? new Set()) {
          if (!visited.has(cid) && nodeMap.has(cid)) children.push(buildClassTree(cid, depth + 1, id));
        }
        for (const iid of indsByClass.get(id) ?? []) {
          if (!visited.has(iid) && nodeMap.has(iid)) {
            visited.add(iid);
            const idata = nodeMap.get(iid)!;
            children.push({ id: iid, label: idata.label, uri: idata.uri, nodeType: 'Individual', children: [], childCount: 0, depth: depth + 1, parentId: id });
          }
        }
        children.sort((a, b) => a.label.localeCompare(b.label));
        return { id, label: data.label, uri: data.uri, nodeType: data.nodeType, children, childCount: 0, depth, parentId: pid };
      }

      function buildPropTree(id: string, depth: number, pid?: string): TreeNode {
        visited.add(id);
        const data = nodeMap.get(id)!;
        const children: TreeNode[] = [];
        for (const cid of propParentToChildren.get(id) ?? new Set()) {
          if (!visited.has(cid) && nodeMap.has(cid)) children.push(buildPropTree(cid, depth + 1, id));
        }
        children.sort((a, b) => a.label.localeCompare(b.label));
        return { id, label: data.label, uri: data.uri, nodeType: data.nodeType, children, childCount: 0, depth, parentId: pid };
      }

      const classRoots: TreeNode[] = [];
      for (const [id, data] of nodeMap) {
        if (data.nodeType === 'Class' && !hasParent.has(id) && !visited.has(id)) classRoots.push(buildClassTree(id, 1));
      }
      for (const [id, data] of nodeMap) {
        if (data.nodeType === 'Class' && !visited.has(id)) { visited.add(id); classRoots.push({ id, label: data.label, uri: data.uri, nodeType: 'Class', children: [], childCount: 0, depth: 1 }); }
      }
      classRoots.sort((a, b) => a.label.localeCompare(b.label));

      const propRoots: TreeNode[] = [];
      for (const [id, data] of nodeMap) {
        if ((data.nodeType === 'ObjectProperty' || data.nodeType === 'DatatypeProperty') && !propHasParent.has(id) && !visited.has(id)) propRoots.push(buildPropTree(id, 1));
      }
      for (const [id, data] of nodeMap) {
        if ((data.nodeType === 'ObjectProperty' || data.nodeType === 'DatatypeProperty') && !visited.has(id)) { visited.add(id); propRoots.push({ id, label: data.label, uri: data.uri, nodeType: data.nodeType, children: [], childCount: 0, depth: 1 }); }
      }
      propRoots.sort((a, b) => a.label.localeCompare(b.label));

      const orphanInds: TreeNode[] = [];
      for (const [id, data] of nodeMap) {
        if (data.nodeType === 'Individual' && !visited.has(id)) { visited.add(id); orphanInds.push({ id, label: data.label, uri: data.uri, nodeType: 'Individual', children: [], childCount: 0, depth: 1 }); }
      }

      const treeRoots: TreeNode[] = [];
      if (classRoots.length > 0) { const b: TreeNode = { id: '__classes__', label: `Classes (${classRoots.length})`, uri: '', nodeType: 'Class', children: classRoots, childCount: 0, depth: 0 }; countDescendants(b); treeRoots.push(b); }
      if (propRoots.length > 0) { const b: TreeNode = { id: '__properties__', label: `Properties (${propRoots.length})`, uri: '', nodeType: 'ObjectProperty', children: propRoots, childCount: 0, depth: 0 }; countDescendants(b); treeRoots.push(b); }
      if (orphanInds.length > 0) { const b: TreeNode = { id: '__individuals__', label: `Individuals (${orphanInds.length})`, uri: '', nodeType: 'Individual', children: orphanInds, childCount: 0, depth: 0 }; countDescendants(b); treeRoots.push(b); }

      const tc = new Map<NodeType, number>();
      for (const data of nodeMap.values()) tc.set(data.nodeType, (tc.get(data.nodeType) ?? 0) + 1);
      setTypeCounts(tc);

      let maxDepth = 0;
      function findDepth(n: TreeNode) { if (n.depth > maxDepth) maxDepth = n.depth; n.children.forEach(findDepth); }
      treeRoots.forEach(findDepth);

      setStats({ classes: tc.get('Class') ?? 0, properties: (tc.get('ObjectProperty') ?? 0) + (tc.get('DatatypeProperty') ?? 0), individuals: tc.get('Individual') ?? 0, depth: maxDepth });
      setRoots(treeRoots);
      setExpanded(new Set(treeRoots.map(r => r.id)));
      refreshStats();

      // Auto-snapshot for undo: save a version after each tree load (triggered by mutations)
      if (!skipSnapshot) {
        try {
          const vName = `studio_auto_v${versionCounterRef.current++}`;
          await mcp.saveVersion(vName);
          setVersionStack(prev => [...prev, vName]);
          snapshotSaved = true;
        } catch (e) {
          console.warn('Auto-version snapshot failed:', e);
        }
      }
    } catch (e) {
      console.error('Failed to load tree:', e);
    } finally {
      if (!skipSnapshot) {
        // Asked for and not saved: the next read of the project file takes it.
        if (!snapshotSaved) stackIsCurrentRef.current = false;
        if (--pendingSnapshotsRef.current === 0) setSnapshotPending(false);
      }
    }
  }, [refreshStats]);

  // Load connections for selected node
  useEffect(() => {
    if (!selectedId) { setConnections([]); setBreadcrumb([]); return; }
    const nodeMap = nodeMapRef.current;
    const nodeData = nodeMap.get(selectedId);
    if (!nodeData) return;

    // Query connections (properties where this class is domain or range)
    const uri = nodeData.uri;
    if (!uri) return;

    mcp.sparqlQuery(`PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX owl: <http://www.w3.org/2002/07/owl#>
SELECT ?prop ?propLabel ?target ?targetLabel ?dir WHERE {
  {
    ?prop rdfs:domain <${uri}> . ?prop rdfs:range ?target .
    OPTIONAL { ?prop rdfs:label ?propLabel } OPTIONAL { ?target rdfs:label ?targetLabel }
    BIND("out" AS ?dir)
  } UNION {
    ?prop rdfs:range <${uri}> . ?prop rdfs:domain ?target .
    OPTIONAL { ?prop rdfs:label ?propLabel } OPTIONAL { ?target rdfs:label ?targetLabel }
    BIND("in" AS ?dir)
  }
  FILTER(!isBlank(?target))
} LIMIT 30`).then(text => {
      const bindings = parseSparqlResults(text);
      const conns = bindings.map(b => ({
        label: (b.dir?.value === 'in' ? '← ' : '→ ') + (b.propLabel?.value || shortUri(b.prop?.value || '')),
        targetId: shortUri(b.target?.value || ''),
        targetLabel: b.targetLabel?.value || shortUri(b.target?.value || ''),
      }));
      setConnections(conns);
    }).catch(() => setConnections([]));
  }, [selectedId]);

  // 'load': `connect` reports connected only once the project file is read.
  useEffect(() => { if (status === 'connected') loadTree('load'); }, [status, loadTree]);
  // Its own registration, removed on unmount without touching LiveChrome's
  // (#421). The notification says whether the graph was edited or only loaded.
  useEffect(() => onGraphChanged(loadTree), [loadTree]);

  // Relabel tree when language filter changes, no re-query needed
  useEffect(() => {
    // Ahead of the early return: a language picked before the first load must
    // still be the one `loadTree` reads when it arrives.
    langFilterRef.current = langFilter;
    if (labelMapRef.current.size === 0) return;
    const lmap = labelMapRef.current;
    setRoots(prev => relabelTree(prev, lmap, langFilter));
    // Also update nodeMapRef so connection labels and breadcrumbs stay in sync
    for (const [id, data] of nodeMapRef.current) {
      const labels = lmap.get(data.uri) ?? [];
      if (labels.length > 0) nodeMapRef.current.set(id, { ...data, label: pickLabel(labels, langFilter, data.uri) });
    }
  }, [langFilter]);

  const toggleExpand = useCallback((id: string) => {
    setExpanded(prev => { const next = new Set(prev); if (next.has(id)) next.delete(id); else next.add(id); return next; });
  }, []);

  const handleSelect = useCallback((node: TreeNode, path: string[]) => {
    if (node.id.startsWith('__')) return;
    setSelectedId(node.id);
    setBreadcrumb(path);
    onNodeSelect({ id: node.id, label: node.label, uri: node.uri });
  }, [onNodeSelect]);

  // Navigate to a connected node
  const navigateTo = useCallback((targetId: string) => {
    // Expand parents to reveal the node, then select it
    function findPath(nodes: TreeNode[], target: string, path: string[]): string[] | null {
      for (const n of nodes) {
        if (n.id === target) return [...path, n.id];
        const found = findPath(n.children, target, [...path, n.id]);
        if (found) return found;
      }
      return null;
    }
    const nodePath = findPath(roots, targetId, []);
    if (nodePath) {
      setExpanded(prev => {
        const next = new Set(prev);
        nodePath.forEach(id => next.add(id));
        return next;
      });
      setSelectedId(targetId);
      const nodeData = nodeMapRef.current.get(targetId);
      if (nodeData) {
        onNodeSelect({ id: targetId, label: nodeData.label, uri: nodeData.uri });
        setBreadcrumb(nodePath.map(id => nodeMapRef.current.get(id)?.label || id));
      }
    }
  }, [roots, onNodeSelect]);

  const normalizedSearch = searchTerm.toLowerCase().trim();

  // Count direct matches (nodes whose own label/id matches, not just ancestor matches)
  const matchCount = useMemo(() => {
    if (!normalizedSearch) return 0;
    let count = 0;
    function walk(n: TreeNode) {
      if (n.label.toLowerCase().includes(normalizedSearch) || n.id.toLowerCase().includes(normalizedSearch)) count++;
      n.children.forEach(walk);
    }
    roots.forEach(walk);
    return count;
  }, [roots, normalizedSearch]);

  const effectiveExpanded = useMemo(() => {
    if (!normalizedSearch) return expanded;
    const auto = new Set<string>();
    function walk(n: TreeNode): boolean {
      const selfMatch = n.label.toLowerCase().includes(normalizedSearch) || n.id.toLowerCase().includes(normalizedSearch);
      let childMatch = false;
      for (const c of n.children) { if (walk(c)) childMatch = true; }
      if (childMatch) auto.add(n.id);
      return selfMatch || childMatch;
    }
    roots.forEach(walk);
    return auto;
  }, [roots, normalizedSearch, expanded]);

  const filteredRoots = useMemo(() => {
    if (hiddenTypes.size === 0) return roots;
    function filterNode(n: TreeNode): TreeNode | null {
      if (hiddenTypes.has(n.nodeType) && !n.id.startsWith('__')) return null;
      const children = n.children.map(filterNode).filter(Boolean) as TreeNode[];
      if (children.length === 0 && n.children.length > 0 && hiddenTypes.has(n.nodeType)) return null;
      return { ...n, children };
    }
    return roots.map(filterNode).filter(Boolean) as TreeNode[];
  }, [roots, hiddenTypes]);

  const flatNodes = useMemo(
    () => flattenTree(filteredRoots, effectiveExpanded, normalizedSearch, 0, [], []),
    [filteredRoots, effectiveExpanded, normalizedSearch]
  );

  const totalHeight = flatNodes.length * ROW_HEIGHT;
  const startIdx = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  const endIdx = Math.min(flatNodes.length, Math.ceil((scrollTop + viewHeight) / ROW_HEIGHT) + OVERSCAN);
  const visibleNodes = flatNodes.slice(startIdx, endIdx);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const onScroll = () => setScrollTop(el.scrollTop);
    const ro = new ResizeObserver(() => setViewHeight(el.clientHeight));
    el.addEventListener('scroll', onScroll, { passive: true });
    ro.observe(el);
    setViewHeight(el.clientHeight);
    return () => { el.removeEventListener('scroll', onScroll); ro.disconnect(); };
  }, []);

  const expandAll = useCallback(() => {
    const all = new Set<string>();
    function walk(n: TreeNode) { if (n.children.length > 0) { all.add(n.id); n.children.forEach(walk); } }
    roots.forEach(walk);
    setExpanded(all);
  }, [roots]);

  const collapseAll = useCallback(() => setExpanded(new Set(roots.map(r => r.id))), [roots]);

  const handleUndo = useCallback(async () => {
    if (versionStack.length < 2 || undoInProgress || snapshotPending) return;
    setUndoInProgress(true);
    try {
      // Roll back to the version before the most recent one
      const target = versionStack[versionStack.length - 2];
      await mcp.rollbackToVersion(target);
      // Every other edit is written to the project file, so an undo is too;
      // otherwise the undone edit comes back at the next start.
      if (!await mcp.saveGraphToFile()) {
        // Put the undone version back, so the graph, the file and the stack
        // still agree and Undo can be tried again.
        onMessage?.('Undo failed: the project file could not be saved.');
        await mcp.rollbackToVersion(versionStack[versionStack.length - 1]);
        return;
      }
      // The target's own snapshot now matches the graph, so it stays on top of
      // the stack: drop only the version being undone, and skip the snapshot the
      // reload would otherwise save. Nothing is dropped unless the rollback and
      // the save both succeeded.
      setVersionStack(prev => prev.slice(0, -1));
      skipSnapshotRef.current = true;
      // Tell every view, not just this one: the tree reloads once through its
      // own subscription, and the 3D graph and the Property Inspector refresh too.
      notifyGraphChanged();
    } catch (e) {
      console.error('Undo failed:', e);
    } finally {
      setUndoInProgress(false);
    }
  }, [versionStack, undoInProgress, snapshotPending, onMessage]);

  const toggleType = useCallback((type: NodeType) => {
    setHiddenTypes(prev => { const next = new Set(prev); if (next.has(type)) next.delete(type); else next.add(type); return next; });
  }, []);

  const typeOrder: NodeType[] = ['Class', 'ObjectProperty', 'DatatypeProperty', 'Individual'];

  return (
    <div className="absolute inset-0 flex flex-col" style={{ background: '#1e1e2e' }}>
      {/* Header */}
      <div style={{ padding: '8px 12px', borderBottom: '1px solid #313244', background: '#181825', flexShrink: 0, display: 'flex', flexDirection: 'column', gap: 6 }}>
        <div style={{ display: 'flex', gap: 8, fontSize: 11, color: '#6c7086', flexWrap: 'wrap' }}>
          {[
            { label: 'classes', value: stats.classes, color: TYPE_COLORS.Class },
            { label: 'properties', value: stats.properties, color: TYPE_COLORS.ObjectProperty },
            { label: 'individuals', value: stats.individuals, color: TYPE_COLORS.Individual },
            { label: 'depth', value: stats.depth, color: '#cdd6f4' },
          ].map(s => (
            <span key={s.label} style={{ display: 'flex', alignItems: 'center', gap: 3 }}>
              <span style={{ color: s.color, fontWeight: 600 }}>{s.value}</span> {s.label}
            </span>
          ))}
        </div>

        <div style={{ position: 'relative', width: '100%' }}>
          <input type="text" placeholder="Search nodes..." value={searchTerm} onChange={e => setSearchTerm(e.target.value)}
            style={{ width: '100%', padding: '5px 10px', paddingRight: normalizedSearch ? 70 : 10, borderRadius: 6, border: '1px solid #313244', background: '#1e1e2e', color: '#cdd6f4', fontSize: 12, outline: 'none', fontFamily: '-apple-system, BlinkMacSystemFont, sans-serif', boxSizing: 'border-box' }} />
          {normalizedSearch && (
            <div style={{ position: 'absolute', right: 6, top: '50%', transform: 'translateY(-50%)', display: 'flex', alignItems: 'center', gap: 4 }}>
              <span style={{ fontSize: 10, color: matchCount > 0 ? '#a6e3a1' : '#f38ba8', whiteSpace: 'nowrap' }}>{matchCount} match{matchCount !== 1 ? 'es' : ''}</span>
              <button onClick={() => setSearchTerm('')} style={{
                background: 'none', border: 'none', color: '#6c7086', cursor: 'pointer', fontSize: 14, padding: '0 2px',
                lineHeight: 1, fontFamily: '-apple-system, BlinkMacSystemFont, sans-serif',
              }} title="Clear search">&times;</button>
            </div>
          )}
        </div>

        {/* Language filter */}
        {availableLangs.length > 0 && (
          <div style={{ display: 'flex', alignItems: 'center', gap: 4, flexWrap: 'wrap' }}>
            <span style={{ fontSize: 10, color: '#585b70' }}>Label:</span>
            {availableLangs.map(lang => (
              <button key={lang} onClick={() => setLangFilter(lang)} style={{
                background: langFilter === lang ? '#89b4fa' : '#1e1e2e',
                border: '1px solid #313244', borderRadius: 4, padding: '1px 6px',
                fontSize: 10, cursor: 'pointer', fontFamily: 'monospace',
                color: langFilter === lang ? '#1e1e2e' : '#6c7086',
                fontWeight: langFilter === lang ? 600 : 400,
              }}>{lang}</button>
            ))}
          </div>
        )}

        <div style={{ display: 'flex', alignItems: 'center', gap: 4, flexWrap: 'wrap' }}>
          {typeOrder.filter(t => (typeCounts.get(t) ?? 0) > 0).map(type => (
            <button key={type} onClick={() => toggleType(type)} style={{
              background: 'none', border: '1px solid #313244', borderRadius: 4, padding: '1px 6px',
              fontSize: 10, cursor: 'pointer', display: 'flex', alignItems: 'center', gap: 3,
              color: hiddenTypes.has(type) ? '#45475a' : '#bac2de',
              opacity: hiddenTypes.has(type) ? 0.4 : 1,
              textDecoration: hiddenTypes.has(type) ? 'line-through' : 'none',
            }}>
              <span style={{ width: 6, height: 6, borderRadius: '50%', background: TYPE_COLORS[type] }} />
              {type} ({typeCounts.get(type) ?? 0})
            </button>
          ))}
          <div style={{ marginLeft: 'auto', display: 'flex', gap: 3 }}>
            <button onClick={handleUndo} disabled={versionStack.length < 2 || undoInProgress || snapshotPending} title={versionStack.length < 2 ? 'No versions to undo' : `Undo to ${versionStack[versionStack.length - 2]}`} style={{
              background: 'none', border: '1px solid #313244', borderRadius: 4, padding: '1px 6px', fontSize: 10, cursor: versionStack.length < 2 || undoInProgress || snapshotPending ? 'not-allowed' : 'pointer',
              color: versionStack.length < 2 || undoInProgress || snapshotPending ? '#45475a' : '#f38ba8',
              opacity: versionStack.length < 2 || undoInProgress || snapshotPending ? 0.4 : 1,
            }}>{undoInProgress ? 'Undoing...' : 'Undo'}</button>
            <button onClick={expandAll} style={{ background: 'none', border: '1px solid #313244', color: '#6c7086', borderRadius: 4, padding: '1px 6px', fontSize: 10, cursor: 'pointer' }}>Expand</button>
            <button onClick={collapseAll} style={{ background: 'none', border: '1px solid #313244', color: '#6c7086', borderRadius: 4, padding: '1px 6px', fontSize: 10, cursor: 'pointer' }}>Collapse</button>
          </div>
        </div>
      </div>

      {/* Breadcrumb */}
      {breadcrumb.length > 1 && (
        <div style={{ padding: '4px 12px', borderBottom: '1px solid #313244', background: '#11111b', fontSize: 10, color: '#585b70', flexShrink: 0, overflow: 'hidden', whiteSpace: 'nowrap', textOverflow: 'ellipsis' }}>
          {breadcrumb.map((seg, i) => (
            <span key={i}>
              {i > 0 && <span style={{ margin: '0 4px', color: '#45475a' }}>/</span>}
              <span style={{ color: i === breadcrumb.length - 1 ? '#cdd6f4' : '#6c7086' }}>{seg}</span>
            </span>
          ))}
        </div>
      )}

      {/* Virtualized tree */}
      <div ref={scrollRef} style={{ flex: 1, overflow: 'auto' }}>
        <div style={{ height: totalHeight, position: 'relative' }}>
          {visibleNodes.map((flat, i) => {
            const { node, indent, isExpanded, hasChildren, isLastChild, parentIsLast, isDirectMatch } = flat;
            const isSelected = selectedId === node.id;
            const color = TYPE_COLORS[node.nodeType] ?? '#a6adc8';
            const isLeaf = !hasChildren;
            const isBranch = node.id.startsWith('__');
            const top = (startIdx + i) * ROW_HEIGHT;
            const isDimmed = normalizedSearch && !isDirectMatch && !isBranch;

            // Search highlight
            let labelEl: React.ReactNode = node.label;
            if (normalizedSearch) {
              const idx = node.label.toLowerCase().indexOf(normalizedSearch);
              if (idx >= 0) {
                labelEl = <>{node.label.slice(0, idx)}<span style={{ background: '#f9e2af33', color: '#f9e2af', borderRadius: 2, padding: '0 1px' }}>{node.label.slice(idx, idx + normalizedSearch.length)}</span>{node.label.slice(idx + normalizedSearch.length)}</>;
              }
            }

            // Tree connector lines
            const lines: React.ReactNode[] = [];
            // Run up to indent-2: the direct-parent column (lvl = indent-1) is handled
            // by the own connector below: mixing both draws a phantom T on last children.
            for (let lvl = 0; lvl < indent - 1; lvl++) {
              // Vertical continuation line for ancestors that are NOT the last child.
              // Column `lvl` belongs to the ancestor at indent `lvl + 1`, not `lvl`:
              // a node at indent k draws its elbow and its sibling line at column
              // k - 1. Gating on `parentIsLast[lvl]` dropped the vertical joining an
              // ancestor to its next sibling across that ancestor's whole subtree,
              // and drew a floating line under an L in the converse case.
              if (lvl + 1 < parentIsLast.length && !parentIsLast[lvl + 1]) {
                lines.push(
                  <span key={`v${lvl}`} style={{
                    position: 'absolute', left: lvl * INDENT_W + 16, top: 0, bottom: 0, width: 1,
                    background: '#313244',
                  }} />
                );
              }
            }
            // Horizontal connector from parent to this node
            if (indent > 0) {
              const x = (indent - 1) * INDENT_W + 16;
              lines.push(
                <span key="h" style={{ position: 'absolute', left: x, top: 0, height: '50%', width: 1, background: '#313244' }} />,
                <span key="hbar" style={{ position: 'absolute', left: x, top: '50%', width: INDENT_W - 6, height: 1, background: '#313244' }} />,
              );
              if (!isLastChild) {
                lines.push(<span key="vb" style={{ position: 'absolute', left: x, top: '50%', bottom: 0, width: 1, background: '#313244' }} />);
              }
            }

            return (
              <div
                key={node.id}
                onClick={() => handleSelect(node, flat.ancestorPath)}
                onDoubleClick={() => hasChildren && toggleExpand(node.id)}
                style={{
                  position: 'absolute', top, left: 0, right: 0, height: ROW_HEIGHT,
                  paddingLeft: indent * INDENT_W + 10, paddingRight: 10,
                  display: 'flex', alignItems: 'center', gap: 6,
                  cursor: 'pointer',
                  background: isSelected ? '#313244' : 'transparent',
                  borderLeft: isSelected ? `2px solid ${color}` : '2px solid transparent',
                  fontSize: isBranch ? 12 : 11,
                  fontWeight: isBranch ? 600 : hasChildren ? 500 : 400,
                  color: isSelected ? '#cdd6f4' : isBranch ? '#cdd6f4' : hasChildren ? '#bac2de' : '#a6adc8',
                  opacity: isDimmed ? 0.35 : 1,
                  fontFamily: '-apple-system, BlinkMacSystemFont, sans-serif',
                  userSelect: 'none',
                }}
                onMouseEnter={e => { if (!isSelected) e.currentTarget.style.background = '#181825'; }}
                onMouseLeave={e => { if (!isSelected) e.currentTarget.style.background = 'transparent'; }}
              >
                {/* Tree lines */}
                {lines}

                {/* Arrow */}
                <span
                  onClick={e => { e.stopPropagation(); if (hasChildren) toggleExpand(node.id); }}
                  style={{
                    width: 14, fontSize: 8, color: '#585b70', flexShrink: 0, textAlign: 'center',
                    transition: 'transform 0.1s',
                    transform: hasChildren ? (isExpanded ? 'rotate(90deg)' : 'rotate(0deg)') : 'none',
                    visibility: hasChildren ? 'visible' : 'hidden',
                  }}
                >{'\u25B6'}</span>

                {/* Type dot */}
                <span style={{
                  width: isLeaf ? 5 : 7, height: isLeaf ? 5 : 7,
                  borderRadius: isLeaf ? '50%' : 2,
                  background: color, flexShrink: 0, opacity: isLeaf ? 0.6 : 1,
                }} />

                {/* Label */}
                <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', flex: 1 }}>{labelEl}</span>

                {/* Child count */}
                {hasChildren && node.childCount > 0 && (
                  <span style={{ fontSize: 9, color: '#45475a', flexShrink: 0 }}>{node.childCount}</span>
                )}
              </div>
            );
          })}
        </div>
      </div>

      {/* Connections panel (shows when node is selected) */}
      {selectedId && connections.length > 0 && (
        <div style={{ maxHeight: 120, overflow: 'auto', borderTop: '1px solid #313244', background: '#181825', padding: '6px 12px', flexShrink: 0 }}>
          <div style={{ fontSize: 9, color: '#585b70', marginBottom: 4, textTransform: 'uppercase', letterSpacing: 1 }}>Connections</div>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 4 }}>
            {connections.map((c, i) => (
              <button key={i} onClick={() => navigateTo(c.targetId)} style={{
                background: '#1e1e2e', border: '1px solid #313244', borderRadius: 4, padding: '2px 8px',
                fontSize: 10, color: '#89b4fa', cursor: 'pointer', display: 'flex', alignItems: 'center', gap: 4,
                fontFamily: '-apple-system, BlinkMacSystemFont, sans-serif',
              }}>
                <span style={{ color: '#585b70' }}>{c.label}</span>
                <span>{c.targetLabel}</span>
              </button>
            ))}
          </div>
        </div>
      )}

      {/* Footer */}
      <div style={{ padding: '4px 12px', borderTop: '1px solid #313244', background: '#181825', fontSize: 9, color: '#45475a', flexShrink: 0 }}>
        Click to inspect · Double-click to expand · Search to filter · Undo to rollback
      </div>
    </div>
  );
}
