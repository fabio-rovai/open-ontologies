<!-- mcp-name: io.github.fabio-rovai/open-ontologies -->

<p align="center">
  <img src="docs/assets/pixel-intro.webp" alt="Open Ontologies" width="480">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>Open Ontologies 读取你的文档，生成一张你的 AI 智能体可以信任的知识图谱。</strong><br>
  图谱中的每条事实都保留着它在原始文档中的那句原文，如果有两份文档对同一条事实说法不一，你会同时看到两者。<br>
  它是用 Rust 编写的单个可执行文件，以 MIT 许可发布。你可以在 Claude Code、Claude Desktop、Cursor 或命令行中使用它。
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><img src="https://img.shields.io/badge/Tesseract%20Semantics-tesseractsemantics.com-111827?style=for-the-badge" alt="Tesseract Semantics"></a>
  <a href="https://github.com/fabio-rovai/open-ontologies/stargazers"><img src="https://img.shields.io/github/stars/fabio-rovai/open-ontologies?style=for-the-badge&logo=github&color=0b5fff" alt="Stars"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg?style=for-the-badge" alt="MIT"></a>
  <a href="https://github.com/fabio-rovai/open-ontologies/pkgs/container/open-ontologies"><img src="https://img.shields.io/badge/GHCR-pull%20the%20image-2496ED?style=for-the-badge&logo=docker&logoColor=white" alt="GHCR"></a>
  <a href="https://github.com/sponsors/fabio-rovai"><img src="https://img.shields.io/github/sponsors/fabio-rovai?style=for-the-badge&label=Sponsor&logo=GitHub%20Sponsors" alt="Sponsors"></a>
</p>

<p align="center">
  <a href="https://www.star-history.com/fabio-rovai/open-ontologies">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending&theme=dark">
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending">
      <img alt="GitHub Trending 当日仓库" src="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending">
    </picture>
  </a>
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>简体中文</strong> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><b>需要企业支持？tesseractsemantics.com</b></a><br>
  <sub>引擎采用 MIT 许可，以后也会一直是 MIT。平台是这个引擎的托管版本。</sub>
</p>

---

## 安装

安装过程很简单。你只需要下载适用于你操作系统（macOS、Linux 或 Windows）的单个文件，仅此而已。

```bash
# macOS (Apple silicon or Intel)
curl -L -o open-ontologies "https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-$(uname -m | sed s/arm64/aarch64/)-apple-darwin"
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/

# Linux (x86_64)
curl -L -o open-ontologies https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-x86_64-unknown-linux-gnu
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/
```

要在 Windows 上安装 Open Ontologies，请从最新发布版本中下载 `open-ontologies-x86_64-pc-windows-msvc.exe`（详见 [docs/windows.md](docs/windows.md)）。Docker、从源码构建以及 Python 包，会在下文面向本体工程师的部分中介绍。

## 读取你自己的文档

这是一个简单的工具，你只需把它指向一个文件夹，里面可以是 PDF、Word 文件、网页、Markdown 或纯文本。只有当一条事实的原句确实出现在文档中时，我们才会保留这条事实，并把那句原文和事实存放在一起。

### 在 Claude Code 中使用，无需密钥

在 Claude Code 中你不需要 API 密钥，因为读取内容的是你自己的智能体。要使用这个服务器，先用下面的命令添加它，然后让 Claude 读取一个文件夹并列出其中的矛盾。

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

```text
Read the documents in ./docs with open-ontologies and list any contradictions.
```

智能体读取文本并提出事实。引擎会把每条引文与文档逐一核对，只保存能够核实的事实，凡是在文档中找不到引文的事实一律丢弃。Claude Desktop、Cursor 和其他客户端的用法见 [docs/quickstart.md](docs/quickstart.md)。

### 在命令行中使用

在命令行中使用时，你需要一个用来读取文档的模型。任何兼容 OpenAI 的端点都可以（例如 OpenAI、本地的 Ollama 或你自己的服务器）。设置好地址和模型名称，然后对一个文件夹运行 `read`。

```bash
export ONTO_LLM_BASE_URL=http://localhost:11434/v1   # a local Ollama; leave it unset to use OPENAI_API_KEY
export ONTO_LLM_MODEL=qwen2.5:14b                     # any model your endpoint serves
open-ontologies read ./docs
```

下面的输出是在 `tests/fixtures/documents-heldout` 中的五份示例文档上打印出来的。进度行、文档列表和存储路径已省略。

```text
Treated 2 wordings as the same relation and 2 names as the same entity, listed below. Read 5 documents in 6 chunks. Kept 19 facts, each with the sentence it came from. Dropped none. Found 4 contradictions: Harrowfield Ceramics Limited's headquarters location is Daskworth (harrowfield-annual-report.pdf, page 2) and Tarnby (regional-news.md); Ostlery Marine Systems plc's board chair is Corvin Hale (company-profiles.html) and Ysolde Marr (board-statement.docx); Pellingham Freight LLP's managing partner is Edric Vane (company-profiles.html) and Tamsin Rook (board-statement.docx); and 1 more.

Contradictions
  Harrowfield Ceramics Limited's headquarters location (single_valued from the extractor)
    Daskworth  harrowfield-annual-report.pdf, page 2
      "Harrowfield Ceramics Limited has its headquarters in Daskworth."
    Tarnby  regional-news.md
      "The head office of Harrowfield Ceramics Limited is in Tarnby."
  Ostlery Marine Systems plc's board chair (single_valued from the extractor)
    Corvin Hale  company-profiles.html
      "The chair of Ostlery Marine Systems plc is Corvin Hale."
    Ysolde Marr  board-statement.docx
      "Ysolde Marr chairs the board of Ostlery Marine Systems plc."
    rests on "chair" as "board chair" (relation, proposed by the extractor)
  Pellingham Freight LLP's managing partner (single_valued from the extractor)
    Edric Vane  company-profiles.html
      "The managing partner of Pellingham Freight is Edric Vane."
    Tamsin Rook  board-statement.docx
      "The managing partner of Pellingham Freight LLP is Tamsin Rook."
    rests on "Pellingham Freight" as "Pellingham Freight LLP" (entity, legal form)
  Quenby Agritech Limited's founding year (single_valued from the extractor)
    2014  quenby-press.txt
      "Quenby Agritech Limited was founded in 2014."
    2016  regional-news.md
      "Quenby Agritech Ltd was founded in 2016."

Treated as the same
  "Pellingham Freight" as "Pellingham Freight LLP" (entity, legal form), 2 facts
  "chair" as "board chair" (relation, proposed by the extractor), 1 fact
```

`read` 命令会先打印一段简短的概要，然后列出文档之间的每一处矛盾，并附上每份文档中的原句，再列出它视为相同的措辞和名称，以及被丢弃的事实及丢弃原因。

## 下一步

- 运行过 `read` 之后，随时运行 `open-ontologies conflicts`，就能再次查看这些矛盾。
- 你可以用 `--ontology` 选项使用自己的模式（schema）。我们只会保留用到该模式术语的事实。
- 要把图谱保存为任何 RDF 工具都能打开的文件，只需在命令后加上 `--out graph.ttl`。
- 在 Claude Code 中，图谱进入存储之后，你就可以在同一会话里向智能体提出关于它的问题，智能体会替你查询存储。
- 这个引擎还能校验本体、对本体进行推理，并为本体的变更制定计划。完整的工具列表见 [docs/tool-reference.md](docs/tool-reference.md)。

## 为什么可以信任它

第一，图谱是普通的 [RDF](https://www.w3.org/RDF/)，也就是关联数据的 Web 标准，因此任何工具都能读取它。第二，你可以添加 [OWL](https://www.w3.org/OWL/) 模式或 [SHACL](https://www.w3.org/TR/shacl/) 规则，引擎会让事实遵守它们。第三，推理机为每个结论给出一份证书，再由一个独立的、在 Lean 4 中证明过的检查器来检查它，所以你不必信任引擎。

## 面向本体工程师

本页其余内容面向已经在使用本体的读者，简要介绍推理机、它的证书，以及你可以如何检查这些证书。

<p align="center">
  <a href="docs/assets/knowledge-graph.zh-CN.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.zh-CN.svg" alt="ies-core.ttl 的动画。灰色的边由人断言，绿色的边由引擎推导得出，所有绿色边都收在同一份证书里，由 Lean 4 检查。随后四个证明器读取同样的子句，但它们的结论只能算作参考意见。伪造的边以红色显示，检查器不予通过。最后，对这个文件毫无意义的问题，系统根本不会去问。" width="100%"></a>
</p>

### 看看引擎是怎么工作的

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="终端里运行着 Lean 证书检查器，旁边的供应商关系图逐步亮起：先出现三条灰色的断言边，接着是三条通过检查的绿色推导边；最后有人伪造了一条结论，同一个检查器当场判定不通过，并标成红色" width="940">
</p>

在演示中，三个三元组进去，三个三元组出来。人只断言了 `ex:Northwind` 位于受制裁的司法管辖区，而它需要强化尽职调查，是引擎推导出来的。任何人都可以核验这个推导，而不必信任引擎、写出这个本体的模型，或作出断言的那个人。

演示最后，有人伪造了结论，前提却保持不变。检查器拒绝了它，并报出对应的规则。终端里显示的是 `oo-horn` 针对 [`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier) 实际打印的输出，只要动画和检查器的结果对不上，就会有测试失败。

### 有证明和没证明的区别

普通推理机也会给你同样的答案。我们给你的是一份写明规则和前提名称的证书，外加一个与引擎不共享任何代码的检查器。如果引擎有 bug，或者有人改动了输出，检查器会拒绝这个答案，以 1 退出，并指出是哪一行、哪条规则。

当工具回答某个东西不可满足时，并不保证这个答案正确，工具也会明说。如果其中一条规则是你自己写的，判定结果会注明它依赖你的规则，并有测试检查这一点。工具测量得到的任何结果都会标注为“测量值”，证明器的意见也绝不会被标成检查器已经认可的结论。

### 它能做什么

| 能力 | 你能得到什么 |
| --- | --- |
| 读取文档 | 来自 PDF、Word、HTML、Markdown 和纯文本的事实，每条都附有它的出处原句，还有文档之间的矛盾 |
| 在 OWL 和 RDFS 上推理 | 物化的推理结果，外加一份可由已验证检查器核对的推导证书 |
| 完整的 OWL 2 DL 推理 | 用 Rust 实现的分类、一致性和可满足性检查，无需 JVM。在 ORE 2015 中它与 HermiT 都跑完的 808 个文件上，没有任何子类关系或不可满足类与 HermiT 相矛盾 |
| 找出一个类为何不可满足 | 导致它的最小公理集合、哪些类是根本原因、哪些类由它们派生而来，以及一个单文件 HTML 报告 |
| 使用自己的规则 | 引擎会执行你写的 SWRL、RIF Core 或 Horn 规则表，并在判定结果里注明规则由你提供 |
| 按 SHACL 校验 | 一份校验报告，出自一个在 W3C 测试集上实测过的求值器 |
| 判断是否可满足 | 一个经过重放和检查的有限模型 |
| 判断是否不一致 | 能认证时给出反驳，否则给出引擎自己的意见，并标明是意见 |
| 为 RAG 检索切片 | 切片是否仍能推出每条主张，每条主张一份证书 |
| 在生产环境中修改本体 | 计划、影响范围与风险评分、锁定 IRI、应用、监控、漂移检测、回滚 |
| 载入结构化数据 | 把 CSV、JSON、XML、YAML、XLSX、Parquet、PostgreSQL 和 DuckDB 转成 RDF |
| 把问题交给证明器 | 一次翻译即可得到 TPTP、CLIF、SMT-LIB 和 LADR，并附上无法导出部分的计数 |
| 在 AI 助手里使用 | 一个面向 Claude、Cursor 和其他客户端的 MCP 服务器 |

### 亲手运行检查器

这三个文件都在仓库里。你需要克隆仓库并安装 Lean 4 工具链（用 [elan](https://github.com/leanprover/elan) 安装），然后就能运行检查器。下面的输出只保留了相关字段。

```bash
$ cd lean && lake build            # builds the checkers, core Lean 4, no Mathlib
$ F=../tests/fixtures/horn

$ lake exe oo-horn check $F/builtin_rules.tsv $F/asserted.tsv $F/good.tsv
{"ok":true,"verdict":"entailed","theorem":"OOCert.entails_of_builtin_horn",
 "means":"every conclusion is true in every model of the asserted graph"}

$ lake exe oo-horn check $F/builtin_rules.tsv $F/asserted.tsv $F/bad_conclusion.tsv
{"ok":false}                        # one IRI in the conclusion changed. exit 1.

$ lake exe oo-horn check $F/user_rules.tsv $F/asserted.tsv $F/good.tsv
{"ok":true,"verdict":"entailed_under_supplied_rules","theorem":"OOCert.horn_certificate_sound"}
```

第三次运行与第一次做的是同样的推理，但其中一条规则是你写的，所以证书只能把这条规则当作假设，这就是证书的判定结果不同的原因。

```mermaid
flowchart LR
  E["Untrusted engine<br/>Rust, or the pure-Python one"] -->|certificate| C["Verified checker<br/>core Lean 4"]
  I["Isabelle/HOL<br/>independent second kernel"] -.->|same bytes| C
  C -->|built-in rules| A["entailed"]
  C -->|your rules| B["entailed_under_supplied_rules"]
  C -->|forged| X["refused, exit 1"]
```

### 在你自己的本体上运行

用你自己写的文件试一试（大约需要一分钟）。你需要 `open-ontologies` 可执行文件，检查时还需要克隆下来的仓库中的 `lean` 文件夹。

```bash
mkdir -p /tmp/oo-demo && cd /tmp/oo-demo
cat > coffee.ttl <<'EOF'
@prefix ex:   <http://example.org/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

ex:Espresso rdfs:subClassOf ex:Coffee .
ex:Coffee   rdfs:subClassOf ex:Drink .
ex:myCup    a               ex:Espresso .
EOF

export OPEN_ONTOLOGIES_STORAGE_MODE=persistent          # in-memory by default, see below
open-ontologies --data-dir /tmp/oo-demo/store load coffee.ttl
open-ontologies --data-dir /tmp/oo-demo/store reason --profile rdfs --certificate /tmp/oo-demo/cert
```

这是一个简单的例子，展示 RDFS 推理机如何从一组给定的三元组推导出新的三元组。推导出来的三元组是：杯子是 Coffee，杯子是 Drink，Espresso 是 Drink 的子类。这次运行留下的目录，正是检查器要读取的那个目录。

```bash
cd open-ontologies/lean        # the lean folder of your clone
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

现在对检查器撒个谎：前提保持不变，伪造一条结论，让它说杯子是 Beer。

```bash
mkdir -p /tmp/oo-demo/forged && cp /tmp/oo-demo/cert/* /tmp/oo-demo/forged/
sed -i '' 's|example.org/Drink>\t<http://example.org/myCup>|example.org/Beer>\t<http://example.org/myCup>|' \
  /tmp/oo-demo/forged/derivations.tsv     # GNU sed: drop the '' after -i
lake exe oo-cert /tmp/oo-demo/forged/asserted.tsv /tmp/oo-demo/forged/derivations.tsv
```

```json
{"ok":false,"asserted":3,"derivations":3,"first_rejected":2,"rule":"rdfs9",
 "conclusion":"<http://example.org/myCup> <...#type> <http://example.org/Beer>",
 "premises":["<http://example.org/myCup> <...#type> <http://example.org/Espresso>",
             "<http://example.org/Espresso> <...#subClassOf> <http://example.org/Drink>"]}
```

检查器不接受这份伪造。它以退出码 1 结束，并给出出错那一行的行号、规则和前提，你可以看出这些前提推不出这条结论。

### 证明里有什么

证明就是两个以制表符分隔的文件，上面那次运行一共 1.3 KB。第一个文件 `asserted.tsv` 存放你的断言。

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

第二个文件 `derivations.tsv` 中，推导过程的每一步占一行，依次写明规则、结论，以及得出这条结论所依据的前提。

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Drink>
```

这就是完整的证明。你可以离线检查它，不需要任何模型，也不依赖任何厂商。检查器逐行读取证明，确认每条结论都能从同一行的前提推出，并确认每条前提要么来自更早的某一行，要么是断言过的。这个检查器有一条可靠性定理：`OOCert.certificate_sound`。

### 谁来检查证书，什么时候检查

证书就是一个文件，谁拿到它，谁就能检查。检查它的可以是每次运行时的你，可以是 CI 里的审阅者，可以是几个月后的审计人员，也可以是另一个智能体，在它依据某条主张采取行动之前。

引擎不对外传输任何数据，也从不连接远程服务器，引擎和检查器只通过磁盘上的文件打交道。明年的审计人员只需要这两个文件和一次 Lean 构建，不需要一份正在运行的本软件。

证书包含这次运行所用断言的摘要。摘要记录在另外两个文件旁边的 `asserted.sha256` 中。手上有这个存储（store）的任何人，都可以对该目录运行 `open-ontologies certificate-check`。它会从存储中计算同样的摘要，并报告两者是否一致。

```bash
open-ontologies --data-dir /tmp/oo-demo/store certificate-check /tmp/oo-demo/cert
```

摘要是把证书绑定到字节上的一种方式，而不是绑定到现实世界的某个状态上。存储即使改过又改回原样，答案也仍然相同。[决策 0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md) 是这件事在类型层面的版本。这项工作仍在进行中。

`reason` 命令默认会把推论写回存储。如果之后的检查发现存储里的三元组比证书列出的多，它会报告这很可能就是原因。只有当存储里有一条本次运行并未得出的三元组时，它才会判定为另一张图。

如果没有指定存储模式，数据就只保存在内存中，除非你设置了 `OPEN_ONTOLOGIES_STORAGE_MODE=persistent`。如果你先运行 load，再单独运行 reason，就会从一个空存储开始，什么也认证不了。工具会提醒你这一点，但这个警告很容易被忽略。不带 `--data-dir` 选项时，演示会写入 `~/.open-ontologies`，和你真正的工作放在一起。

[docs/decisions](docs/decisions/) 列出了这背后的规则，以及这些规则抓到的问题。

### 过去只能靠信任的三件事

![三项结论，均已用引擎实际运行核验](docs/assets/certified-claims.zh-CN.svg)

对照表会写明一个匹配类型，过去却没有任何机制去核验它。引擎会分别对两边推理，通过映射对比两边各自能推出什么，然后报告证据所支持的最严格的匹配类型。如果推理结果撑不起某个 `exactMatch`，报告会将其降级并附上原因，还会列出对照表漏掉的每一个术语，输出为合法的 SSSOM。

这项检查只比较两个术语在各自层级中的位置，并不比较它们的含义。这意味着它很擅长否定一个匹配类型，却永远无法把匹配类型变得更强。你可能会注意到，同一个已映射父项下的两个兄弟术语看起来完全一样。缺失的父项被称为“缺口”，没有可比较内容的行不会被认证。

`crosswalk-probe` 是一个更严格的流程。它把翻译后的声明带入目标本体，再推理一次。所谓冲突，就是目标本体与映射带进来的内容相矛盾，这时需要由人来解决。

如果一张图里说鸟会飞、企鹅是鸟、企鹅不会飞，这张图就是不一致的，引擎会找出冲突。在这个工具里，每个语境都是一个独立推理的模块。当 n 个模块中有 k 个蕴涵某条事实时，这条事实就被视为处处为真。

`oo-matcert` 按定义重新计算矩阵乘积，并凭一条定理予以接受，仅适用于整数。Freivalds 检验是开销更小的替代办法，但它只能给出概率，因此会作为意见报告，并附上它的误差界。浮点运算只报告容差，因为在实数上做的证明对 IEEE-754 什么也说明不了。

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

### 本工具证明了什么

| 你想知道 | 你会得到 | 依据的定理 |
| --- | --- | --- |
| 这个 OWL 本体蕴涵什么 | 一份推导证书 | `OOCert.certificate_sound` |
| 按我自己的规则能推出什么 | 一份证书，判定结果注明依赖你的规则 | `OOCert.horn_certificate_sound` |
| 是否可满足 | 一个有限模型 | `Dl.satisfiable_of_checkModel` |
| 求解器给的模型靠得住吗 | 重放过的模型 | `Fol.satisfiable_of_check` |
| 是否存在矛盾 | 一份反驳证明 | `OOCert.refutation_sound` |
| 数据是否符合 SHACL 形状 | 一份校验报告 | `Shacl.validate_spec` |
| 检索切片是否仍然支持这个答案 | 逐条主张的蕴涵检查结果 | `OOCert.certificate_sound` |

检索切片的目标不应该是 100% 的覆盖率，而是切片足以检索到你需要的信息。覆盖你 99% 数据的检索切片，可能会丢掉你需要的某条三元组，而只有 60% 的更小切片却可能保住所有重要的主张。你真正需要的是蕴涵保持。对于这类切片，工具能够判定这一性质，每条主张一份证书，[决策 0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md) 解释了原因。

`onto_module_extract` 函数基于某个签名计算语法局部性模块。局部性模块是完整本体的一个子集，它保留了完整本体在这些术语上的全部蕴涵。这是 Cuenca Grau 等人的一个定理（JAIR 31，2008），[lean/](lean/) 中没有对它的机器检查。

报告会列出这个模块漏掉的、落在该签名范围内的所有结论。在 pizza 本体中，这个模块包含 1,345 条公理中的 238 条。这次运行共发现 2,583 处差异，其中没有一处是丢失的结论。

`onto_conservative_check` 用同样的机制回答一个问题：加入这些公理后，涉及本体原有名称的推论会不会有任何变化？[决策 0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md) 中有详细说明。

### 其他安装方式

这个镜像只提供 linux/amd64 版本，所以在搭载 Apple 芯片的 Mac 上会以模拟方式运行。你需要保留 `-i` 参数，因为服务器会通过 stdin/stdout 与你通信；如果想让它看到你的文件，还需要挂载一个文件夹。

```bash
docker run --rm -i --platform linux/amd64 -v "$PWD:/work" -w /work ghcr.io/fabio-rovai/open-ontologies:latest serve
```

从源码构建需要 Rust 1.89 或更高版本。克隆仓库，然后构建。

```bash
git clone https://github.com/fabio-rovai/open-ontologies.git && cd open-ontologies
cargo build --release --features embeddings,plugins,sql
```

PyPI 上的 Python 包 `open-ontologies-lite` 是连接 Oxigraph 引擎的一个更轻量的桥接层，并自带 MCP 服务器。不需要安装 Rust。

```bash
pip install open-ontologies-lite
```

`serve` 会启动一个 MCP 服务器，它作为通过 stdin 和 stdout 通信的 JSON-RPC 服务器运行。在终端里启动后，它看起来像卡住了，因为它在等待客户端发来请求。在终端里工作时，可以使用其他命令。

### 接入其他客户端

在 macOS 上使用 Claude Desktop 时，需要把下面这段配置添加到 `~/Library/Application Support/Claude/claude_desktop_config.json`，然后重启 Claude Desktop。

```json
{
  "mcpServers": {
    "open-ontologies": {
      "command": "/usr/local/bin/open-ontologies",
      "args": ["serve"]
    }
  }
}
```

Cursor、Windsurf、Zed 和 VS Code 的配置方法见 [docs/quickstart.md](docs/quickstart.md)。

## Star 历史

<a href="https://star-history.com/#fabio-rovai/open-ontologies&Date">
  <img src="https://api.star-history.com/svg?repos=fabio-rovai/open-ontologies&type=Date" alt="Star history" width="600">
</a>
