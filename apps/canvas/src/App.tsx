import { useEffect, useRef, useState } from "react";
import {
  Background,
  Controls,
  MiniMap,
  ReactFlow,
  ReactFlowProvider,
  applyNodeChanges,
  useReactFlow,
  type Connection,
  type Edge,
  type NodeChange,
} from "@xyflow/react";
import {
  defaultProjectPath,
  errorText,
  pickProjectFile,
  projectFileStamp,
  readProjectFile,
  writeProjectFile,
} from "./files";
import { nodeTypes, type ModelNode } from "./ModelNode";
import {
  DIAGRAM_KINDS,
  addDiagram,
  addEdge as addProjectEdge,
  addNode,
  applyPositions,
  deleteEdge,
  deleteNode,
  diagramById,
  layoutDiagram,
  parseProject,
  setEdgeLabel,
  setNodeName,
  type Project,
} from "./project";

const KIND_LABEL: Record<string, string> = {
  class: "类图",
  "use-case": "用例图",
  sequence: "时序图",
  communication: "通信图",
  activity: "活动图",
  "state-machine": "状态机图",
  component: "组件图",
  deployment: "部署图",
  "composite-structure": "组合结构图",
  requirement: "需求图",
  "mind-map": "思维导图",
  "data-flow": "数据流图",
  "entity-relationship": "ER 图",
  timing: "时间图",
  matrix: "矩阵图",
};

type Tool = { id: string; label: string; semantic?: string; edge?: string };

const TOOLS: Record<string, Tool[]> = {
  "use-case": [
    { id: "select", label: "选择" },
    { id: "actor", label: "参与者", semantic: "actor" },
    { id: "use-case", label: "用例", semantic: "use-case" },
    { id: "package", label: "包", semantic: "package" },
    { id: "boundary", label: "边界", semantic: "boundary" },
    { id: "assoc", label: "关联", edge: "关联" },
    { id: "include", label: "包含", edge: "包含" },
    { id: "extend", label: "扩展", edge: "扩展" },
    { id: "general", label: "泛化", edge: "泛化" },
    { id: "note", label: "注释", semantic: "note" },
  ],
  class: [
    { id: "select", label: "选择" },
    { id: "class", label: "类", semantic: "class" },
    { id: "interface", label: "接口", semantic: "interface" },
    { id: "assoc", label: "关联", edge: "关联" },
    { id: "general", label: "泛化", edge: "泛化" },
    { id: "depend", label: "依赖", edge: "依赖" },
    { id: "note", label: "注释", semantic: "note" },
  ],
  sequence: [
    { id: "select", label: "选择" },
    { id: "lifeline", label: "生命线", semantic: "lifeline" },
    { id: "actor", label: "参与者", semantic: "actor" },
    { id: "message", label: "消息", edge: "消息" },
  ],
  activity: [
    { id: "select", label: "选择" },
    { id: "action", label: "动作", semantic: "action" },
    { id: "decision", label: "判断", semantic: "decision" },
    { id: "flow", label: "控制流", edge: "控制流" },
  ],
  "state-machine": [
    { id: "select", label: "选择" },
    { id: "state", label: "状态", semantic: "state" },
    { id: "transition", label: "转移", edge: "转移" },
  ],
  "data-flow": [
    { id: "select", label: "选择" },
    { id: "process", label: "加工", semantic: "process" },
    { id: "datastore", label: "存储", semantic: "datastore" },
    { id: "external", label: "外部", semantic: "external" },
    { id: "flow", label: "数据流", edge: "数据流" },
  ],
  "entity-relationship": [
    { id: "select", label: "选择" },
    { id: "entity", label: "实体", semantic: "entity" },
    { id: "relationship", label: "联系", semantic: "relationship" },
    { id: "link", label: "联系", edge: "联系" },
  ],
};

const EMPTY: Project = { version: 1, name: "未命名", diagrams: [] };

type Selection = { kind: "node" | "edge"; id: string };
type LeftTab = "structure" | "diagrams" | "search";
type ContextMenu = { x: number; y: number; diagramId: string | null };

function toolsFor(kind: string): Tool[] {
  return TOOLS[kind] ?? [
    { id: "select", label: "选择" },
    { id: "node", label: "图元", semantic: "node" },
    { id: "edge", label: "连线", edge: "连线" },
    { id: "note", label: "注释", semantic: "note" },
  ];
}

function toFlowNodes(project: Project, diagramId: string): ModelNode[] {
  const diagram = diagramById(project, diagramId);
  if (!diagram) {
    return [];
  }
  return diagram.nodes.map((node) => ({
    id: node.id,
    type: "model",
    position: { x: node.x, y: node.y },
    data: { label: node.name, semantic: node.semantic },
  }));
}

function toFlowEdges(project: Project, diagramId: string): Edge[] {
  const diagram = diagramById(project, diagramId);
  if (!diagram) {
    return [];
  }
  const ids = new Set(diagram.nodes.map((node) => node.id));
  return diagram.edges
    .filter((edge) => ids.has(edge.source) && ids.has(edge.target))
    .map((edge) => ({
      id: edge.id,
      source: edge.source,
      target: edge.target,
      label: edge.label || undefined,
      type: "smoothstep",
    }));
}

function editingFieldFocused(): boolean {
  const active = document.activeElement;
  return active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement;
}

function CanvasApp() {
  const { fitView, screenToFlowPosition } = useReactFlow();
  const [project, setProject] = useState<Project>(EMPTY);
  const [diagramId, setDiagramId] = useState("");
  const [openTabs, setOpenTabs] = useState<string[]>([]);
  const [nodes, setNodes] = useState<ModelNode[]>([]);
  const [edges, setEdges] = useState<Edge[]>([]);
  const [pathInput, setPathInput] = useState("");
  const [selection, setSelection] = useState<Selection | null>(null);
  const [draft, setDraft] = useState("");
  const [status, setStatus] = useState("正在打开 .env 中的项目");
  const [error, setError] = useState<string | null>(null);
  const [leftTab, setLeftTab] = useState<LeftTab>("structure");
  const [filter, setFilter] = useState("");
  const [toolId, setToolId] = useState("select");
  const [connectFrom, setConnectFrom] = useState<string | null>(null);
  const [menu, setMenu] = useState<ContextMenu | null>(null);
  const [menuOpen, setMenuOpen] = useState<string | null>(null);

  const projectRef = useRef(project);
  const diagramIdRef = useRef(diagramId);
  const selectionRef = useRef<Selection | null>(null);
  const draftRef = useRef("");
  const savePathRef = useRef("");
  const nodesRef = useRef(nodes);
  const draggingRef = useRef(false);
  const writingRef = useRef(false);
  const writesPendingRef = useRef(0);
  const stampRef = useRef("");
  const generationRef = useRef(0);
  const writeChainRef = useRef(Promise.resolve());

  useEffect(() => {
    projectRef.current = project;
  }, [project]);

  function showDiagram(next: Project, nextDiagramId: string, fit: boolean) {
    diagramIdRef.current = nextDiagramId;
    setDiagramId(nextDiagramId);
    setOpenTabs((current) => (nextDiagramId && !current.includes(nextDiagramId) ? [...current, nextDiagramId] : current));
    const flowNodes = toFlowNodes(next, nextDiagramId);
    nodesRef.current = flowNodes;
    setNodes(flowNodes);
    setEdges(toFlowEdges(next, nextDiagramId));
    setToolId("select");
    setConnectFrom(null);
    if (fit) {
      window.requestAnimationFrame(() => {
        void fitView({ duration: 0 });
      });
    }
  }

  function replaceProject(next: Project, preferredDiagramId: string, fit: boolean) {
    projectRef.current = next;
    setProject(next);
    const diagram = diagramById(next, preferredDiagramId) ?? next.diagrams[0];
    selectionRef.current = null;
    setSelection(null);
    draftRef.current = "";
    setDraft("");
    setOpenTabs(diagram ? [diagram.id] : []);
    showDiagram(next, diagram?.id ?? "", fit);
  }

  function persist(next: Project) {
    const path = savePathRef.current;
    const generation = generationRef.current;
    if (!path) {
      setStatus("还没有项目路径");
      return;
    }
    writesPendingRef.current += 1;
    writeChainRef.current = writeChainRef.current.then(async () => {
      writingRef.current = true;
      try {
        if (generation !== generationRef.current) {
          return;
        }
        await writeProjectFile(path, next);
        if (savePathRef.current === path) {
          stampRef.current = await projectFileStamp(path);
          setStatus("已保存");
          setError(null);
        }
      } catch (caught) {
        setError(errorText(caught));
      } finally {
        writesPendingRef.current -= 1;
        writingRef.current = false;
      }
    });
  }

  function commitProject(next: Project, syncFlow: boolean) {
    projectRef.current = next;
    setProject(next);
    if (syncFlow) {
      const flowNodes = toFlowNodes(next, diagramIdRef.current);
      nodesRef.current = flowNodes;
      setNodes(flowNodes);
      setEdges(toFlowEdges(next, diagramIdRef.current));
    }
    persist(next);
  }

  function labelFor(current: Project, id: string, selected: Selection | null): string {
    const diagram = diagramById(current, id);
    if (!diagram) {
      return current.name;
    }
    if (!selected) {
      return diagram.name;
    }
    if (selected.kind === "node") {
      return diagram.nodes.find((node) => node.id === selected.id)?.name ?? "";
    }
    return diagram.edges.find((edge) => edge.id === selected.id)?.label ?? "";
  }

  function commitDraft() {
    const selected = selectionRef.current;
    const id = diagramIdRef.current;
    const current = projectRef.current;
    const value = draftRef.current;
    if (!id || !current) {
      return;
    }
    if (!selected) {
      const diagram = diagramById(current, id);
      if (!diagram || diagram.name === value) {
        return;
      }
      const next: Project = {
        ...current,
        diagrams: current.diagrams.map((item) => (item.id === id ? { ...item, name: value } : item)),
      };
      commitProject(next, false);
      return;
    }
    const next = selected.kind === "node" ? setNodeName(current, id, selected.id, value) : setEdgeLabel(current, id, selected.id, value);
    if (next === current) {
      return;
    }
    if (selected.kind === "node") {
      setNodes((currentNodes) => {
        const updated = currentNodes.map((node) =>
          node.id === selected.id ? { ...node, data: { ...node.data, label: value } } : node,
        );
        nodesRef.current = updated;
        return updated;
      });
    } else {
      setEdges((currentEdges) => currentEdges.map((edge) => (edge.id === selected.id ? { ...edge, label: value || undefined } : edge)));
    }
    commitProject(next, false);
  }

  function chooseSelection(next: Selection | null) {
    commitDraft();
    selectionRef.current = next;
    setSelection(next);
    const value = labelFor(projectRef.current, diagramIdRef.current, next);
    draftRef.current = value;
    setDraft(value);
  }

  async function openPath(rawPath: string) {
    const path = rawPath.trim();
    if (!path) {
      setError("请先填写项目路径");
      return;
    }
    setError(null);
    try {
      const loaded = parseProject(await readProjectFile(path));
      generationRef.current += 1;
      savePathRef.current = path;
      setPathInput(path);
      replaceProject(loaded, diagramIdRef.current, true);
      stampRef.current = await projectFileStamp(path);
      setStatus(`已打开 ${loaded.name}`);
    } catch (caught) {
      setError(errorText(caught));
    }
  }

  async function reloadFromDisk(quiet: boolean) {
    const path = savePathRef.current;
    if (!path) {
      return;
    }
    if (quiet && (draggingRef.current || writingRef.current || writesPendingRef.current > 0 || editingFieldFocused())) {
      return;
    }
    try {
      if (quiet) {
        const stamp = await projectFileStamp(path);
        if (stamp === stampRef.current) {
          return;
        }
      }
      const loaded = parseProject(await readProjectFile(path));
      const stamp = await projectFileStamp(path);
      if (quiet && (draggingRef.current || writesPendingRef.current > 0 || editingFieldFocused())) {
        return;
      }
      generationRef.current += 1;
      const keep = diagramById(loaded, diagramIdRef.current)?.id ?? loaded.diagrams[0]?.id ?? "";
      replaceProject(loaded, keep, false);
      stampRef.current = stamp;
      setStatus(quiet ? "磁盘文件已变化，已重新加载" : "已重新加载");
      setError(null);
    } catch (caught) {
      if (!quiet) {
        setError(errorText(caught));
      }
    }
  }

  const reloadRef = useRef(reloadFromDisk);
  reloadRef.current = reloadFromDisk;
  const removeRef = useRef(removeSelected);
  removeRef.current = removeSelected;
  const saveRef = useRef(() => persist(projectRef.current));
  saveRef.current = () => persist(projectRef.current);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const path = await defaultProjectPath();
        if (!cancelled) {
          await openPath(path);
        }
      } catch (caught) {
        if (!cancelled) {
          setError(errorText(caught));
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    const timer = window.setInterval(() => {
      void reloadRef.current(true);
    }, 1500);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (editingFieldFocused()) {
        return;
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        saveRef.current();
      }
      if (event.key === "Delete") {
        event.preventDefault();
        removeRef.current();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  function onNodesChange(changes: NodeChange<ModelNode>[]) {
    setNodes((current) => {
      const next = applyNodeChanges(changes, current);
      nodesRef.current = next;
      return next;
    });
  }

  function onNodeDragStart() {
    draggingRef.current = true;
  }

  function onNodeDragStop(_event: unknown, node: ModelNode, dragged: ModelNode[]) {
    draggingRef.current = false;
    const id = diagramIdRef.current;
    const current = projectRef.current;
    if (!id || !current) {
      return;
    }
    const moved = dragged.length > 0 ? dragged : [node];
    try {
      commitProject(
        applyPositions(current, id, moved.map((item) => ({ id: item.id, x: item.position.x, y: item.position.y }))),
        false,
      );
    } catch (caught) {
      setError(errorText(caught));
    }
  }

  function onConnect(connection: Connection) {
    const id = diagramIdRef.current;
    const current = projectRef.current;
    if (!id || !current || !connection.source || !connection.target) {
      return;
    }
    try {
      const added = addProjectEdge(current, id, connection.source, connection.target, "");
      commitProject(added.project, true);
      chooseSelection({ kind: "edge", id: added.id });
    } catch (caught) {
      setError(errorText(caught));
    }
  }

  function removeSelected() {
    const selected = selectionRef.current;
    const id = diagramIdRef.current;
    const current = projectRef.current;
    if (!selected || !id || !current) {
      setStatus("先选中图元或边");
      return;
    }
    const next = selected.kind === "node" ? deleteNode(current, id, selected.id) : deleteEdge(current, id, selected.id);
    selectionRef.current = null;
    setSelection(null);
    draftRef.current = "";
    setDraft("");
    commitProject(next, true);
  }

  function switchDiagram(nextDiagramId: string) {
    if (nextDiagramId === diagramIdRef.current) {
      return;
    }
    commitDraft();
    selectionRef.current = null;
    setSelection(null);
    draftRef.current = "";
    setDraft("");
    showDiagram(projectRef.current, nextDiagramId, true);
  }

  function closeTab(id: string) {
    setOpenTabs((current) => {
      const next = current.filter((item) => item !== id);
      if (diagramIdRef.current === id) {
        const fallback = next[next.length - 1] ?? "";
        showDiagram(projectRef.current, fallback, false);
      }
      return next;
    });
  }

  function placeAt(semantic: string, label: string, x: number, y: number) {
    const id = diagramIdRef.current;
    const current = projectRef.current;
    if (!id || !current) {
      setError("先新建一张图");
      return;
    }
    try {
      const added = addNode(current, id, label, semantic, x, y);
      commitProject(added.project, true);
      chooseSelection({ kind: "node", id: added.id });
    } catch (caught) {
      setError(errorText(caught));
    }
  }

  function createDiagram(kind: string) {
    try {
      const added = addDiagram(projectRef.current, kind, KIND_LABEL[kind] ?? kind);
      commitProject(added.project, false);
      switchDiagram(added.id);
      setStatus(`已新建${KIND_LABEL[kind] ?? kind}`);
      setMenu(null);
      setMenuOpen(null);
    } catch (caught) {
      setError(errorText(caught));
    }
  }

  function tidy() {
    const id = diagramIdRef.current;
    const current = projectRef.current;
    if (!id || !current) {
      return;
    }
    try {
      commitProject(layoutDiagram(current, id), true);
      window.requestAnimationFrame(() => void fitView({ duration: 0 }));
    } catch (caught) {
      setError(errorText(caught));
    }
  }

  function deleteDiagram(id: string) {
    const next: Project = { ...projectRef.current, diagrams: projectRef.current.diagrams.filter((diagram) => diagram.id !== id) };
    const fallback = diagramIdRef.current === id ? next.diagrams[0]?.id ?? "" : diagramIdRef.current;
    setOpenTabs((current) => current.filter((item) => item !== id && next.diagrams.some((diagram) => diagram.id === item)));
    projectRef.current = next;
    setProject(next);
    showDiagram(next, fallback, false);
    persist(next);
    setMenu(null);
  }

  const active = diagramById(project, diagramId);
  const tools = toolsFor(active?.kind ?? "");
  const activeTool = tools.find((tool) => tool.id === toolId) ?? tools[0];
  const query = filter.trim().toLowerCase();
  const visibleDiagrams = project.diagrams.filter((diagram) => {
    if (!query) {
      return true;
    }
    return diagram.name.toLowerCase().includes(query) || (KIND_LABEL[diagram.kind] ?? diagram.kind).includes(filter.trim());
  });

  return (
    <div className="shell" onClick={() => { setMenu(null); setMenuOpen(null); }}>
      <header className="menu-bar">
        {[
          ["文件", [["打开", () => void pickProjectFile().then((path) => { if (path) { void openPath(path); } })], ["保存", () => persist(projectRef.current)], ["刷新", () => void reloadFromDisk(false)]]],
          ["编辑", [["删除", removeSelected]]],
          ["图", DIAGRAM_KINDS.map((kind) => [KIND_LABEL[kind] ?? kind, () => createDiagram(kind)] as [string, () => void])],
          ["对齐", [["整理布局", tidy]]],
          ["视图", [["适应窗口", () => void fitView({ duration: 0 })]]],
        ].map(([label, items]) => (
          <div className="menu" key={String(label)}>
            <button type="button" className={menuOpen === label ? "active" : ""} onClick={(event) => { event.stopPropagation(); setMenuOpen(menuOpen === label ? null : String(label)); }}>
              {label as string}
            </button>
            {menuOpen === label ? (
              <div className="menu-pop" onClick={(event) => event.stopPropagation()}>
                {(items as [string, () => void][]).map(([name, action]) => (
                  <button type="button" key={name} onClick={action}>{name}</button>
                ))}
              </div>
            ) : null}
          </div>
        ))}
      </header>
      <div className="toolbar">
        <button type="button" onClick={() => void pickProjectFile().then((path) => { if (path) { void openPath(path); } })}>打开</button>
        <button type="button" onClick={() => persist(projectRef.current)}>保存</button>
        <button type="button" onClick={removeSelected}>删除</button>
        <label className="path">
          项目
          <input value={pathInput} onChange={(event) => setPathInput(event.target.value)} onKeyDown={(event) => { if (event.key === "Enter") { void openPath(pathInput); } }} />
        </label>
      </div>
      <div className="body">
        <aside className="nav">
          <div className="tabs">
            {(["structure", "diagrams", "search"] as LeftTab[]).map((tab) => (
              <button type="button" key={tab} className={leftTab === tab ? "active" : ""} onClick={() => setLeftTab(tab)}>
                {tab === "structure" ? "结构" : tab === "diagrams" ? "图" : "搜索"}
              </button>
            ))}
          </div>
          <input className="filter" value={filter} placeholder="过滤" onChange={(event) => setFilter(event.target.value)} />
          <div className="tree">
            <button type="button" className="tree-root" onContextMenu={(event) => { event.preventDefault(); setMenu({ x: event.clientX, y: event.clientY, diagramId: null }); }}>
              {project.name}
            </button>
            {(leftTab === "search" && query
              ? project.diagrams.flatMap((diagram) => [
                  ...(diagram.name.toLowerCase().includes(query) ? [{ diagramId: diagram.id, label: diagram.name, nodeId: null as string | null }] : []),
                  ...diagram.nodes.filter((node) => node.name.toLowerCase().includes(query)).map((node) => ({ diagramId: diagram.id, label: `${diagram.name} / ${node.name}`, nodeId: node.id })),
                ])
              : visibleDiagrams.map((diagram) => ({ diagramId: diagram.id, label: `${diagram.name}  ${KIND_LABEL[diagram.kind] ?? diagram.kind}`, nodeId: null }))
            ).map((row) => (
              <button
                type="button"
                key={`${row.diagramId}-${row.nodeId ?? row.label}`}
                className={diagramId === row.diagramId && !row.nodeId ? "active" : ""}
                onClick={() => {
                  switchDiagram(row.diagramId);
                  if (row.nodeId) {
                    chooseSelection({ kind: "node", id: row.nodeId });
                  }
                }}
                onContextMenu={(event) => {
                  event.preventDefault();
                  setMenu({ x: event.clientX, y: event.clientY, diagramId: row.diagramId });
                }}
              >
                {row.label}
              </button>
            ))}
          </div>
          <form className="props" onSubmit={(event) => { event.preventDefault(); commitDraft(); }}>
            <strong>属性</strong>
            <label>名称<input value={draft} onChange={(event) => { draftRef.current = event.target.value; setDraft(event.target.value); }} /></label>
            <span className="muted">{selection ? selection.kind : active ? KIND_LABEL[active.kind] ?? active.kind : "项目"}</span>
            <button type="submit">应用名称</button>
          </form>
        </aside>
        <main className="editor">
          <div className="tab-strip">
            {openTabs.map((id) => {
              const diagram = diagramById(project, id);
              return (
                <span key={id} className={id === diagramId ? "tab active" : "tab"}>
                  <button type="button" onClick={() => switchDiagram(id)}>{diagram?.name ?? id}</button>
                  <button type="button" className="close" onClick={() => closeTab(id)}>×</button>
                </span>
              );
            })}
          </div>
          <div className="tool-strip">
            {tools.map((tool) => (
              <button type="button" key={tool.id} className={tool.id === activeTool?.id ? "active" : ""} onClick={() => { setToolId(tool.id); setConnectFrom(null); setStatus(tool.semantic ? `在画布单击放置${tool.label}` : tool.edge ? `先点起点，再点终点：${tool.label}` : "选择、拖动或点选"); }}>
                {tool.label}
              </button>
            ))}
          </div>
          <div className="flow">
            <ReactFlow
              nodes={nodes}
              edges={edges}
              nodeTypes={nodeTypes}
              onNodesChange={onNodesChange}
              onNodeDragStart={onNodeDragStart}
              onNodeDragStop={onNodeDragStop}
              onConnect={onConnect}
              onPaneClick={(event) => {
                if (!activeTool?.semantic) {
                  chooseSelection(null);
                  return;
                }
                const point = screenToFlowPosition({ x: event.clientX, y: event.clientY });
                placeAt(activeTool.semantic, activeTool.label, point.x, point.y);
              }}
              onNodeClick={(_event, node) => {
                if (activeTool?.edge) {
                  if (!connectFrom) {
                    setConnectFrom(node.id);
                    setStatus(`起点 ${node.data.label}，再点终点`);
                    return;
                  }
                  if (connectFrom !== node.id && diagramId) {
                    const added = addProjectEdge(projectRef.current, diagramId, connectFrom, node.id, activeTool.edge);
                    commitProject(added.project, true);
                    setStatus(`已连线：${activeTool.edge}`);
                  }
                  setConnectFrom(null);
                  return;
                }
                chooseSelection({ kind: "node", id: node.id });
              }}
              onEdgeClick={(_event, edge) => chooseSelection({ kind: "edge", id: edge.id })}
              fitView
              proOptions={{ hideAttribution: true }}
            >
              <Background />
              <Controls showInteractive={false} />
              <MiniMap />
            </ReactFlow>
          </div>
        </main>
      </div>
      <footer className="status">
        <span>输出</span>
        <span>{status}</span>
        {error ? <span className="error">{error}</span> : null}
      </footer>
      {menu ? (
        <div className="context" style={{ left: menu.x, top: menu.y }} onClick={(event) => event.stopPropagation()}>
          <div className="submenu">
            <span>新建图</span>
            <div>
              {DIAGRAM_KINDS.map((kind) => (
                <button type="button" key={kind} onClick={() => createDiagram(kind)}>{KIND_LABEL[kind] ?? kind}</button>
              ))}
            </div>
          </div>
          {menu.diagramId ? (
            <>
              <button type="button" onClick={() => { switchDiagram(menu.diagramId!); setMenu(null); }}>打开</button>
              <button type="button" onClick={() => deleteDiagram(menu.diagramId!)}>删除</button>
            </>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}

export function App() {
  return (
    <ReactFlowProvider>
      <CanvasApp />
    </ReactFlowProvider>
  );
}
