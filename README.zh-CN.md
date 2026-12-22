<p align="center">
  <img src="docs/assets/pixel-intro.webp" alt="Open Ontologies" width="480">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>为生产环境里的本体规划变更，应用之前就把所有后果看清楚。<br>
  然后把证明交给审阅者，对方不必信任你，也能自己核验。</strong><br>
  Open Ontologies 用 Rust 编写，发布形式是单个可执行文件。
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><strong>tesseractsemantics.com</strong></a>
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
  <a href="README.md">English</a> · <strong>简体中文</strong> · <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <a href="https://open-ontologies-try.vercel.app/?sample=epc-sample.csv&auto=1&lang=zh"><img src="https://img.shields.io/badge/%E2%96%B6%20%E5%9C%A8%E6%B5%8F%E8%A7%88%E5%99%A8%E9%87%8C%E8%AF%95%E4%B8%80%E8%AF%95-e11d48?style=for-the-badge&labelColor=e11d48&color=e11d48" alt="在浏览器里试一试" height="44"></a>
</p>

<p align="center">
  <sub>上传一张表格，就能得到一个本体，每一行都附有依据。再改动一个单元格，看 SHACL 形状如何把错误找出来。
  页面上的一切都跑在正式发布的可执行文件上。</sub>
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><b>需要企业支持？tesseractsemantics.com</b></a><br>
  <sub>引擎采用 MIT 许可，以后也会一直是 MIT。平台是这个引擎的托管版本。</sub>
</p>

---

<p align="center">
  <a href="docs/assets/knowledge-graph.zh-CN.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.zh-CN.svg" alt="ies-core.ttl 的动画。灰色的边由人断言，绿色的边由引擎推导得出，所有绿色边都收在同一份证书里，由 Lean 4 检查。随后四个证明器读取同样的子句，但它们的结论只能算作参考意见。伪造的边以红色显示，检查器不予通过。最后，对这个文件毫无意义的问题，系统根本不会去问。" width="100%"></a>
</p>

## 看看引擎是怎么工作的

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="终端里运行着 Lean 证书检查器，旁边的供应商关系图逐步亮起：先出现三条灰色的断言边，接着是三条通过检查的绿色推导边；最后有人伪造了一条结论，同一个检查器当场判定不通过，并标成红色" width="940">
</p>

三个三元组进去，三个三元组出来。人只断言了 `ex:Northwind` 位于受制裁的司法管辖区，“需要强化尽职调查”这一点是引擎*推导*出来的。别人可以核验这个推导，而且不必信任你，不必信任这个引擎，甚至不必信任写出这个本体的模型。

注意看最后几秒。有人伪造了一条结论，两条前提却原封不动。同一个检查器当即拒绝，并报出对应的规则。终端里的每一行，都是 `oo-horn` 针对 [`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier) 中的测试数据实际打印出来的。有个测试会重新运行检查器，只要动画和检查器的结果对不上，测试就会失败。

## 有证明和没证明的区别

| | 普通推理机 | Open Ontologies |
| --- | --- | --- |
| 答案 | `Northwind needs enhanced due diligence` | 同样的答案 |
| 答案为什么成立 | “推理机说是这样” | 一份证书，写明用到的每条规则和每条前提 |
| 谁能核验答案 | 另一个实现也许会算出同样的结果，有些推理机还会附带解释，但这两样都没法交给经过验证的检查器核对 | 任何人都可以，只要用一个与引擎不共享任何代码的检查器 |
| 引擎有 bug 时 | 另一个实现可能给出不同结果，但你只能知道两者中有一个错了 | 检查器拒绝这个答案，exit 1 |
| 有人改动了输出 | 根本发现不了 | 检查器会拒绝，并指出是哪一行、哪条规则 |
| 其中一条规则是你自己写的 | 报告看起来一模一样 | 判定结果会变，并有测试确保它会变 |
| 审计人员拿到什么 | 一张截图 | 一个可以自己重新核验的文件 |
| 对“不可满足”答案的保证 | 断言 | **没有保证，工具也会明说** |

工具测量得到的数值，都会注明是*测量*值；证明器的输出仅供参考，也绝不会被写成检查器已经认可的结论。详见[本工具证明了什么，又没有证明什么](#本工具证明了什么)。

## 它能做什么

| 能力 | 你能得到什么 |
| --- | --- |
| 在 OWL 和 RDFS 上推理 | 物化的推理结果，外加一份可由已验证检查器核对的推导证书 |
| 使用自己的规则 | 引擎会执行你写的 SWRL、RIF Core 或 Horn 规则表，并在判定结果里注明规则由你提供 |
| 按 SHACL 校验 | 一份校验报告，出自一个在 W3C 测试集上实测过的求值器，不只是自称通过 |
| 判断是否可满足 | 一个经过重放和检查的有限模型，不只是一句“是” |
| 判断是否不一致 | 能认证就给出反驳；认证不了时，返回引擎自己的判断，并标明仅供参考 |
| 为 RAG 检索数据切片 | 逐条检查每个主张是否仍能推出，因为即使覆盖率高达 99%，也可能恰好丢掉最关键的那条三元组 |
| 在生产环境中修改本体 | 计划、影响范围与风险评分、锁定 IRI、应用、监控、漂移检测、回滚 |
| 载入真实数据 | 把 CSV、JSON、XML、YAML、XLSX、Parquet、PostgreSQL 和 DuckDB 转成 RDF |
| 把问题交给证明器 | 一次翻译即可得到 TPTP、CLIF、SMT-LIB 和 LADR，无法导出的部分会逐一列出并计数 |
| 在 AI 助手里使用 | 一个 MCP 服务器，Claude 或 Cursor 可以在对话中调用全部功能 |

## 亲手运行检查器

这三个文件都在仓库里，下面的输出只保留了关键字段。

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

重点看第三条。推理完全一样，但其中一条规则是你写的，所以证书只能把这条规则当作假设带着走，没法把它确立为事实。这就是判定结果会变的原因；要是哪天它不再变了，测试就会报错。

```mermaid
flowchart LR
  E["Untrusted engine<br/>Rust, or the pure-Python one"] -->|certificate| C["Verified checker<br/>core Lean 4"]
  I["Isabelle/HOL<br/>independent second kernel"] -.->|same bytes| C
  C -->|built-in rules| A["entailed"]
  C -->|your rules| B["entailed_under_supplied_rules"]
  C -->|forged| X["refused, exit 1"]
```

## 在你自己的本体上运行

这些测试数据随仓库一起提供。现在换成你自己写的文件试一遍，一分钟就够。

```bash
mkdir /tmp/oo-demo && cd /tmp/oo-demo
cat > coffee.ttl <<'EOF'
@prefix ex:   <http://example.org/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

ex:Espresso rdfs:subClassOf ex:Coffee .
ex:Coffee   rdfs:subClassOf ex:Drink .
ex:myCup    a               ex:Espresso .
EOF

export OPEN_ONTOLOGIES_STORAGE_MODE=persistent          # in-memory by default, see below
open-ontologies --data-dir /tmp/oo-demo/store load coffee.ttl
open-ontologies --data-dir /tmp/oo-demo/store reason --profile rdfs --certificate ./cert
```

三个三元组进去，三个三元组出来：杯子是 Coffee，杯子是 Drink，Espresso 是 Drink 的子类。这一步任何 RDFS 推理机都能做到，不同之处在于这次运行留下的那个目录。

```bash
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

现在对检查器撒个谎。前提保持不变，伪造一条结论，让它说杯子是 Beer：

```bash
cp -r /tmp/oo-demo/cert /tmp/oo-demo/forged
sed -i '' 's|example.org/Drink>\t<http://example.org/myCup>|example.org/Beer>\t<http://example.org/myCup>|' \
  /tmp/oo-demo/forged/derivations.tsv     # GNU sed: drop the '' after -i
lake exe oo-cert /tmp/oo-demo/forged/asserted.tsv /tmp/oo-demo/forged/derivations.tsv
```

```json
{"ok":false,"asserted":3,"derivations":3,"first_rejected":2,"rule":"rdfs9",
 "conclusion":"<http://example.org/myCup> <...#type> <http://example.org/Beer>",
 "premises":["<http://example.org/myCup> <...#type> <http://example.org/Coffee>",
             "<http://example.org/Coffee> <...#subClassOf> <http://example.org/Drink>"]}
```

命令以退出码 1 结束，并给出出错那一行的行号。它还会指出规则、列出前提，你自己就能看出这些前提推不出这条结论。

### 证明里有什么

证明就是两个以制表符分隔的文件，上面那次运行一共 1.3 KB。`asserted.tsv` 存放你的断言：

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

`derivations.tsv` 每一步占一行：先是规则，然后是结论，最后是这条结论所依据的前提。

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Coffee>          <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
```

这就是完整的证明。整个核验过程可以完全离线完成，不依赖任何模型，也不依赖任何厂商。

检查器逐行读取，按这一行注明的规则，从这一行的前提重新推出结论，再确认每条前提要么是断言，要么来自**更早**某一行的结论。这样的检查器谁都能写，但这一个有可靠性定理作保证。

### 谁来检查证书，什么时候检查

证书就是一个文件，谁拿到它，都可以随时检查。

| 谁 | 什么时候 | 运行什么 |
| --- | --- | --- |
| 日常开发中的你 | 每次运行后、相信答案之前 | `lake exe oo-cert`，和推理机放在一起跑 |
| 审阅者 | 变更合入时 | 在 CI 里跑同一条命令，检查这次运行产出的文件 |
| 几个月后的审计人员 | 引擎早已更新换代之后 | 同一条命令，检查归档的文件 |
| 另一个智能体 | 收到不受信任的智能体发来的结论时 | 同一条命令，在据此行动之前运行 |

工具不会对外传输任何数据，也不会连接任何远程服务器。引擎和检查器只通过磁盘上的文件打交道，两者之间没有任何协议，表格最后两行正是因此才成立。明年要核验某个结论的审计人员，只需要那两个文件，再构建一次 Lean 即可，完全不必运行本软件。

证书还会记录这次运行所用断言的摘要，存放在另外两个文件旁边的 `asserted.sha256` 中。只要手上有这个存储（store），就可以运行 `certificate-check <dir>`：它会读取摘要，从存储中重新计算一遍，再报告两者是否一致。

这种核对也有局限，命令会明确告诉你。摘要只能把证书和具体的字节绑定起来，无法和现实世界的某个状态绑定，所以存储即使改过又改回原样，结果也一样。在类型层面解决这个问题的工作记录在 [ADR 0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md) 中，目前仍未完成。

有一种情况值得说明，因为你迟早会遇到。`reason` 默认会把推论写回存储，因此这样运行过之后再检查，就会发现存储里的三元组比证书列出的多。报告会说明多出的三元组正是这么来的，不会因此把存储判定为另一张图。只有当存储里出现了本次运行结论之外的三元组，报告才会判定为*另一张图*。

有两个默认设置容易让人踩坑。第一，除非设置了 `OPEN_ONTOLOGIES_STORAGE_MODE=persistent`，否则存储只在内存中，所以先 `load` 再 `reason` 会从一个空存储开始，什么也认证不了。工具会给出警告，但很容易被忽略。第二，`--data-dir` 是命令行参数，不是环境变量，所以不带它跑演示会写进 `~/.open-ontologies`，跟你真正的工作混在一起。

遵守这些规则要花不少功夫，但已经值回票价：[docs/decisions](docs/decisions/) 列出了每条规则，以及每条规则抓到的问题。

## 过去只能靠信任的三件事

![三项结论，均已用引擎实际运行核验](docs/assets/certified-claims.zh-CN.svg)

对照表会写明一个匹配类型，过去却没有任何机制去核验它。现在引擎会分别对两边推理，再通过映射本身对比两边各自能推出什么，最后报告证据支持的最严格的匹配类型。

如果推理结果撑不起某个 `exactMatch`，它就会被降级，并附上原因。报告还会列出对照表里漏掉的所有术语，而大多数对照表文件恰恰缺了这份清单。输出是合法的 SSSOM，你现有的工具就能直接读取。

这项检查比较的是两个术语在各自层级中的位置，并不比较它们的含义，所以同一个已映射父项下的两个兄弟术语，在它看来没有区别。正因如此，它可以否定一个匹配类型，但从不会把匹配升级。如果映射漏掉了某个父项，报告会把它列为缺口。某一行如果没有可比较的内容，报告会如实说明，也不会认证它。

还有一项比降级更严格的检查。引擎会把翻译后的声明导入目标本体，再推理一次。如果出现冲突，就说明目标本体与映射带进来的内容相矛盾，需要由人来解决。这项检查用 `crosswalk-probe` 运行。

不同语境可能互相矛盾。鸟会飞；企鹅是鸟，可企鹅不会飞。把这些放进同一张图，图就会自相矛盾，引擎能找出这个冲突。所以引擎改为让每个模块单独推理：n 个模块里有 k 个蕴涵某条事实时，它就记为"处处为真"。

数值结果现在也能带上证书了。`oo-matcert` 按定义重新计算矩阵乘积，通过时打印 `MatCert.mul_of_check`。这个保证只对整数成立。Freivalds 检验开销更小，但只能给出概率，因此结果仅供参考，并会同时打印误差界。浮点运算只报告容差，因为在实数上做的证明对 IEEE-754 什么也说明不了。

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

## 本工具证明了什么

| 你想知道 | 你会得到 | 依据的定理 |
| --- | --- | --- |
| 这个 OWL 本体蕴涵什么 | 一份推导证书 | `OOCert.certificate_sound` |
| 按我自己的规则能推出什么 | 一份证书，判定结果注明依赖你的规则 | `OOCert.horn_certificate_sound` |
| 是否可满足 | 一个有限模型 | `Dl.satisfiable_of_checkModel` |
| 求解器给的模型靠得住吗 | 重放过的模型 | `Fol.satisfiable_of_check` |
| 是否存在矛盾 | 一份反驳证明 | `OOCert.refutation_sound` |
| 数据是否符合 SHACL 形状 | 一份校验报告 | `Shacl.validate_spec` |
| 检索切片是否仍然支持这个答案 | 逐条主张的蕴涵检查结果 | `OOCert.certificate_sound` |

覆盖率 99% 的检索切片，可能偏偏丢掉答案需要的那条三元组；覆盖率只有 60% 的切片，却可能保住每一条重要的主张。覆盖率只是个代理指标，切片越大，它自然越高。

所以拿覆盖率来调优的检索器，学到的只是多取一些三元组，这和取对三元组并不是一回事。你真正需要的性质是蕴涵保持。对于这类切片，工具能够真正判定这一性质，并为每条主张生成一份证书。详见 [ADR 0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md)。

测量损失只是退而求其次的办法，最好的办法是找一个什么都不会丢的子集。`onto_module_extract` 就能算出这样的子集：基于某个签名的语法局部性模块。完整本体在这些术语上能推出的任何结论，这个子集同样能推出。

这个保证来自 Cuenca Grau、Horrocks、Kazakov 和 Sattler 的一个定理（JAIR 31，2008）。本工具只是*引用*这个定理，项目里没有对它做任何机器验证。[lean/](lean/) 下没有任何文件涉及局部性，报告也照实这么说。

因此，报告不会援引本项目证明过的任何定理。它提供的是实测结果：把本体和模块分别推理到不动点，然后列出模块漏掉的、落在该签名范围内的所有结论。在本仓库的 pizza 本体上，模块包含 1,345 条公理中的 238 条。

实测共发现 2,583 处差异，但没有一条结论丢失。`onto_conservative_check` 把同样的机制用于本体的版本演进，只回答一个问题：加入这些公理后，涉及本体原有名称的推论会不会有任何变化？详见 [ADR 0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md)。

## 安装

```bash
# macOS (Apple Silicon)
curl -LO https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-aarch64-apple-darwin
chmod +x open-ontologies-aarch64-apple-darwin && mv open-ontologies-aarch64-apple-darwin /usr/local/bin/open-ontologies

# Linux (x86_64)
curl -LO https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-x86_64-unknown-linux-gnu
chmod +x open-ontologies-x86_64-unknown-linux-gnu && mv open-ontologies-x86_64-unknown-linux-gnu /usr/local/bin/open-ontologies

# Docker
docker pull ghcr.io/fabio-rovai/open-ontologies:latest

# From source (Rust 1.89+)
cargo build --release --features embeddings,plugins,sql
```

Intel macOS、原生 Windows 和其他系统，请参阅 [docs/quickstart.md](docs/quickstart.md) 和 [docs/windows.md](docs/windows.md)。

Docker 镜像只提供 linux/amd64 版本，所以在 Apple 芯片的 Mac 上需要以模拟方式运行：`docker run --rm -i --platform linux/amd64 ghcr.io/fabio-rovai/open-ontologies:latest`。

`serve` 命令会启动一个通过 stdin 和 stdout 收发 JSON-RPC 的 MCP 服务器。启动后它看起来像卡住了，其实是在等客户端连接，这是正常的。在终端里请改用 CLI 子命令，例如 `open-ontologies validate <file.ttl>`。

## 接入 Claude

使用 Claude Code 时，在项目目录中运行以下命令。

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

在 macOS 上使用 Claude Desktop 时，将以下配置添加到 `~/Library/Application Support/Claude/claude_desktop_config.json`。

```json
{
  "mcpServers": {
    "open-ontologies": {
      "command": "/path/to/open-ontologies",
      "args": ["serve"]
    }
  }
}
```

重启 Claude Desktop 后，就能使用 `onto_*` 工具了。Cursor、Windsurf、Zed 和 VS Code 的配置方法见 [docs/quickstart.md](docs/quickstart.md)。

## Star 历史

<a href="https://star-history.com/#fabio-rovai/open-ontologies&Date">
  <img src="https://api.star-history.com/svg?repos=fabio-rovai/open-ontologies&type=Date" alt="Star history" width="600">
</a>
