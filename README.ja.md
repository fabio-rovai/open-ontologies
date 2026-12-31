<!-- mcp-name: io.github.fabio-rovai/open-ontologies -->

<p align="center">
  <img src="docs/assets/pixel-intro.webp" alt="Open Ontologies" width="480">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>Open Ontologies は、文書を読み取り、AI エージェントが信頼できる知識グラフを作ります。</strong><br>
  グラフのすべての事実には、元の文書にあった文がそのまま残ります。ある事実について二つの文書が食い違っていれば、その両方を確認できます。<br>
  Rust 製の単一バイナリで、MIT ライセンスで公開しています。Claude Code、Claude Desktop、Cursor、またはコマンドラインから使えます。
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
      <img alt="GitHub トレンドの本日のリポジトリ" src="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending">
    </picture>
  </a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <strong>日本語</strong> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><b>エンタープライズサポートが必要な方は tesseractsemantics.com へ</b></a><br>
  <sub>エンジンは MIT ライセンスで、今後も MIT のままです。プラットフォームは、このエンジンのホスト版です。</sub>
</p>

---

## インストール

インストールは簡単です。お使いの OS(macOS、Linux、Windows)に合ったファイルを一つダウンロードするだけで完了します。

```bash
# macOS (Apple silicon or Intel)
curl -L -o open-ontologies "https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-$(uname -m | sed s/arm64/aarch64/)-apple-darwin"
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/

# Linux (x86_64)
curl -L -o open-ontologies https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-x86_64-unknown-linux-gnu
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/
```

Windows にインストールするには、最新リリースから `open-ontologies-x86_64-pc-windows-msvc.exe` をダウンロードしてください(詳しくは [docs/windows.md](docs/windows.md) を参照)。Docker、ソースからのビルド、Python パッケージについては、後半のオントロジーエンジニア向けの節で説明します。

## 手元の文書を読み取る

PDF、Word ファイル、Web ページ、Markdown、テキストが入ったフォルダーを指定するだけのシンプルなツールです。事実は、その文が実際に文書の中にある場合にだけ残し、その文を事実と一緒に保存します。

### Claude Code から(API キー不要)

Claude Code では、お使いのエージェント自身が内容を読むため、API キーは要りません。次のコマンドでサーバーを追加し、フォルダーを読んで矛盾を一覧にするよう Claude に頼んでください。

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

```text
Read the documents in ./docs with open-ontologies and list any contradictions.
```

エージェントが文章を読み、事実を提案します。エンジンは引用を一つずつ文書と照合し、確認できた事実だけを保存します。引用が文書の中に見つからない事実は破棄します。Claude Desktop、Cursor、その他のクライアントについては [docs/quickstart.md](docs/quickstart.md) を参照してください。

### コマンドラインから

コマンドラインから使う場合は、文書を読むためのモデルが必要です。OpenAI 互換のエンドポイントであれば何でも使えます(OpenAI、ローカルの Ollama、自前のサーバーなど)。アドレスとモデル名を設定し、フォルダーに対して `read` を実行します。

```bash
export ONTO_LLM_BASE_URL=http://localhost:11434/v1   # a local Ollama; leave it unset to use OPENAI_API_KEY
export ONTO_LLM_MODEL=qwen2.5:14b                     # any model your endpoint serves
open-ontologies read ./docs
```

次の出力は、`tests/fixtures/documents-heldout` にある五つのサンプル文書に対して実際に表示されたものです。進捗の行、文書の一覧、ストアのパスは省略しています。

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

`read` コマンドは、まず短い要約を表示します。続いて、文書間の矛盾をそれぞれの文書の文とともに一覧にし、同じものとして扱った表現や名前、破棄した事実とその理由を示します。

## 次のステップ

- `read` の実行後は、いつでも `open-ontologies conflicts` で矛盾をもう一度確認できます。
- `--ontology` オプションで独自のスキーマを使えます。その場合、スキーマの用語を使う事実だけを残します。
- どの RDF ツールでも開けるファイルにグラフを保存するには、コマンドに `--out graph.ttl` を付けるだけです。
- Claude Code では、グラフがストアに入れば、同じセッションの中でエージェントにグラフについて質問できます。エージェントが代わりにストアへ問い合わせます。
- このエンジンは、オントロジーの検証や推論、変更計画の作成もできます。ツールの全一覧は [docs/tool-reference.md](docs/tool-reference.md) を参照してください。

## 信頼できる理由

第一に、グラフはリンクトデータの Web 標準である普通の [RDF](https://www.w3.org/RDF/) なので、どのツールでも読めます。第二に、[OWL](https://www.w3.org/OWL/) でスキーマを、[SHACL](https://www.w3.org/TR/shacl/) で規則を追加でき、エンジンは事実がそれらに従うようにします。第三に、推論器は結論ごとに証明書を出し、Lean 4 で証明された別の検査器がそれを検査するので、エンジンを信頼する必要がありません。

## オントロジーエンジニアの方へ

ここから先は、すでにオントロジーを扱っている方に向けた内容です。推論器とその証明書、そして証明書を検査する方法を簡単に紹介します。

<p align="center">
  <a href="docs/assets/knowledge-graph.ja.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.ja.svg" alt="ies-core.ttl のアニメーション。灰色のエッジは人が表明したもの、緑のエッジはエンジンが導出したもので、Lean 4 がそのすべてを収めた一つの証明書を検査します。次に四つの証明器が同じ節を読みますが、その報告は意見として扱います。偽造された行は赤で示され、検査器に拒否されます。最後に、このファイルでは意味をなさない質問が、問われる前に退けられます。" width="100%"></a>
</p>

### エンジンの動作を見る

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="ターミナルで Lean の証明書検査器が動き、隣で仕入先のグラフが順に光ります。表明された灰色のエッジが三本、検査器が受け入れた緑の導出エッジが三本現れ、最後に結論が一つ偽造されると、同じ検査器がそれを拒否して赤で示します" width="940">
</p>

デモでは、三つのトリプルが入り、三つのトリプルが出てきます。人が表明するのは、`ex:Northwind` が制裁対象の法域にあるということだけです。強化されたデューデリジェンス(enhanced due diligence)が必要だという結論は、エンジンが導出します。エンジンも、オントロジーを書いたモデルも、表明した人も信頼することなく、誰でもこの導出を検査できます。

デモの最後では、前提をそのままにして結論だけが偽造されます。検査器はそれを拒否し、該当する規則の名前を示します。ターミナルに映っているのは [`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier) に対する実際の `oo-horn` の出力で、アニメーションと検査器が食い違えばテストが失敗します。

### 証明がある場合とない場合

普通の推論器でも同じ答えは出ます。このツールはそれに加えて、規則と前提の名前を記した証明書と、エンジンとコードを一切共有しない検査器を提供します。エンジンにバグがあっても、誰かが出力を書き換えても、検査器はその答えを拒否し、終了コード 1 で終わり、該当する行と規則を示します。

充足不能だという回答には、正しいという保証がなく、ツール自身がそう明記します。規則の一つが利用者のものであれば、判定には、その規則に依存していると記され、実際にそう記されることをテストで確かめています。ツールが測定したものには「測定値」と表示し、証明器の意見を、検査器が受け入れたかのように表示することは決してありません。

### このツールでできること

| 機能 | 得られるもの |
| --- | --- |
| 文書を読み取る | PDF、Word、HTML、Markdown、テキストから取り出した事実(それぞれ元の文付き)と、文書間の矛盾 |
| OWL と RDFS で推論する | 実体化された推論結果と、検証済みの検査器が受け入れる導出証明書 |
| OWL 2 DL の全体で推論する | 分類、無矛盾性、充足可能性。Rust で動き、JVM は不要です。HermiT と本ツールの両方が処理を終えた ORE 2015 の 808 ファイルでは、HermiT と矛盾する包摂関係や充足不能クラスはありませんでした |
| クラスが充足不能になる理由を調べる | 原因となる公理の最小集合、根本原因のクラスとそこから派生したクラスの区別、1 ファイルの HTML レポート |
| 独自の規則を使う | SWRL、RIF Core、Horn 規則表の規則を評価し、それが利用者の規則であることを判定に記録 |
| SHACL で検証する | W3C テストスイートで測定した評価器によるレポート |
| 充足可能かどうかを尋ねる | 再現して検査した有限モデル |
| 矛盾しているかどうかを尋ねる | 証明書を出せる場合は反駁。出せない場合は、意見と明示したエンジンの見解 |
| RAG 用のスライスを取り出す | スライスが各主張をなお含意するかどうか。主張ごとに証明書を一つ |
| 本番環境のオントロジーを変更する | 計画、影響範囲、リスクスコア、IRI のロック、適用、監視、ドリフト、ロールバック |
| 構造化データを読み込む | CSV、JSON、XML、YAML、XLSX、Parquet、PostgreSQL、DuckDB から RDF へ |
| 問題を証明器に渡す | 一つの変換から TPTP、CLIF、SMT-LIB、LADR を出力し、出力できないものの件数も表示 |
| AI アシスタントから使う | Claude、Cursor、その他のクライアント向けの MCP サーバー |

### 検査器を自分で動かす

三つのファイルはリポジトリに入っています。リポジトリをクローンし、([elan](https://github.com/leanprover/elan) で)Lean 4 のツールチェーンをインストールすれば、検査器を実行できます。以下の出力は、関係するフィールドだけに絞っています。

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

三番目の実行は最初の実行と同じ推論をしますが、規則の一つが利用者のものです。証明書はその規則を仮定としてしか扱えないため、判定が異なります。

```mermaid
flowchart LR
  E["Untrusted engine<br/>Rust, or the pure-Python one"] -->|certificate| C["Verified checker<br/>core Lean 4"]
  I["Isabelle/HOL<br/>independent second kernel"] -.->|same bytes| C
  C -->|built-in rules| A["entailed"]
  C -->|your rules| B["entailed_under_supplied_rules"]
  C -->|forged| X["refused, exit 1"]
```

### 自分のオントロジーで試す

自分で書いたファイルで試してみてください(1 分ほどで終わります)。`open-ontologies` のバイナリと、検査のためにクローンしたリポジトリの `lean` フォルダーが必要です。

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

これは、与えられたトリプルから RDFS 推論器がどのようにトリプルを導出するかを示す簡単な例です。出てくるトリプルは、カップは Coffee である、カップは Drink である、Espresso は Drink のサブクラスである、の三つです。この実行が残すディレクトリを、そのまま検査器が読み取ります。

```bash
cd open-ontologies/lean        # the lean folder of your clone
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

今度は検査器に嘘をついてみましょう。前提はそのままにして結論を一つ偽造し、カップは Beer だということにします。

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

検査器はこの偽造を見逃しません。終了コード 1 で終わり、問題のある行の番号、規則、前提を示すので、その前提が結論を裏付けていないことを確かめられます。

### 証明の中身

証明はタブ区切りの二つのファイルで、上の実行では合わせて 1.3 KB です。一つ目の `asserted.tsv` には、利用者の主張が入っています。

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

二つ目の `derivations.tsv` には、導出の各ステップが 1 行ずつ入り、規則、結論、その結論を導いた前提が並びます。

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Drink>
```

証明はこれがすべてです。モデルにもベンダーにも頼らず、オフラインで検査できます。検査器は証明を 1 行ずつ読み、各結論がその行の前提から導かれること、そして各前提がそれより前の行にあるか、表明されたものであることを確認します。検査器には健全性定理 `OOCert.certificate_sound` があります。

### 誰が、いつ証明書を検査するのか

証明書はただのファイルなので、持っている人なら誰でも検査できます。実行のたびに自分で検査しても、CI でレビュアーが検査しても、数か月後に監査人が検査しても、主張に基づいて動く前に別のエージェントが検査してもかまいません。

エンジンは何もストリーミングせず、外部への通信も行いません。エンジンと検査器の接点は、ディスク上のファイルだけです。来年の監査人に必要なのは、二つのファイルと Lean のビルドであって、稼働中のこのソフトウェアではありません。

この証明書には、実行時の表明のダイジェストが含まれています。ダイジェストは、ほかの二つのファイルと並ぶ `asserted.sha256` に記録されます。ストアを持っている人なら誰でも、このディレクトリに対して `open-ontologies certificate-check` を実行できます。このコマンドはストアから同じダイジェストを計算し、二つが一致するかどうかを報告します。

```bash
open-ontologies --data-dir /tmp/oo-demo/store certificate-check /tmp/oo-demo/cert
```

ダイジェストは証明書をバイト列に結び付けるもので、世界の状態に結び付けるものではありません。ストアが変わってから元に戻れば、答えは同じままです。[決定 0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md) は、これを型のレベルで扱ったものです。この部分はまだ作業中です。

`reason` コマンドは、既定で推論結果をストアに書き込みます。その後の検査で、証明書に載っているより多くのトリプルが見つかった場合は、それが考えられる原因だと報告します。別のグラフだと判定するのは、その実行が結論していないトリプルがストアにある場合だけです。

保存モードを指定しない場合、データはメモリに置かれます。永続化するには `OPEN_ONTOLOGIES_STORAGE_MODE=persistent` を設定してください。load を実行してから別に reason を実行すると、空のストアから始まり、何も認証されません。ツールはそのことを知らせますが、警告は見落としがちです。`--data-dir` オプションを付けないと、デモは実際の作業データの隣、`~/.open-ontologies` に書き込みます。

[docs/decisions](docs/decisions/) には、こうした動作の背後にある規則と、それによって見つかった問題をまとめています。

### かつては信じるしかなかった三つの主張

![三つの主張。それぞれをエンジンの実際の実行と照合しています](docs/assets/certified-claims.ja.svg)

対応表(crosswalk)には一致の種類が書かれていますが、以前はそれを検査するものがありませんでした。エンジンは両側を別々に推論し、マッピングを通してそれぞれが含意する内容を比較して、証拠が裏付ける最も厳密な一致の種類を報告します。含意が `exactMatch` を裏付けない場合、レポートは理由を添えて格下げし、対応表に含まれていない用語をすべて、有効な SSSOM で一覧にします。

この検査が比較するのは、二つの用語がそれぞれの階層で占める位置だけで、用語の意味ではありません。そのため、一致の種類を反駁するのは得意ですが、より強い種類に格上げすることはできません。対応付けられた同じ親の下にある二つの兄弟用語が、同一に見えることもあります。欠けている親は「ギャップ」と呼び、比較するものがない行は認証しません。

`crosswalk-probe` は、より厳しい手順です。変換した主張を対象のオントロジーに持ち込み、もう一度推論します。衝突とは、マッピングが持ち込んだ内容と対象のオントロジーが矛盾することで、人が解決する必要があります。

一つのグラフに、鳥は飛ぶ、ペンギンは鳥である、ペンギンは飛ばない、と書かれていれば、そのグラフは矛盾しており、エンジンは衝突を見つけます。このツールでは、文脈はそれぞれ単独で推論するモジュールです。n 個のモジュールのうち k 個が含意する事実は、どこでも真とみなします。

`oo-matcert` は、行列積を定義どおりに計算し直し、定理に基づいて受け入れるシステムで、対象は整数だけです。Freivalds の検査はより安価な代替手段ですが、得られるのは確率だけなので、誤りの上限を添えた意見として報告します。浮動小数点については許容誤差を報告します。実数についての証明は、IEEE-754 について何も語らないからです。

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

### このツールが証明すること

| 質問 | 得られるもの | 検査の根拠 |
| --- | --- | --- |
| この OWL は何を含意するか | 導出証明書 | `OOCert.certificate_sound` |
| 自分の規則の下で何が導かれるか | 利用者の規則に依存すると判定に記した証明書 | `OOCert.horn_certificate_sound` |
| これは充足可能か | 有限モデル | `Dl.satisfiable_of_checkModel` |
| ソルバーのモデルは本物か | 再現して確認したモデル | `Fol.satisfiable_of_check` |
| これは矛盾しているか | 反駁 | `OOCert.refutation_sound` |
| このデータはシェイプに適合するか | 検証レポート | `Shacl.validate_spec` |
| 検索スライスは今も答えを裏付けるか | 主張ごとの保存結果 | `OOCert.certificate_sound` |

検索スライスの目標は、100% のカバレッジではなく、必要な情報を取り出すのに足りるスライスを得ることです。データの 99% をカバーするスライスでも、必要なトリプルを一つ失うことがあります。一方、60% の小さなスライスが、重要な主張をすべて保つこともあります。求めるべきなのは含意の保存です。こうしたスライスについては、ツールが主張ごとに一つの証明書を付けて判定します。その理由は[決定 0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md) で説明しています。

`onto_module_extract` 関数は、シグネチャに対する構文的局所性モジュールを計算します。局所性モジュールはオントロジー全体の部分集合で、それらの用語についてオントロジー全体が含意する内容をすべて保存します。これは Cuenca Grau らの定理(JAIR 31, 2008)によるもので、[lean/](lean/) にはその機械検証はありません。

レポートには、このモジュールが取りこぼした、シグネチャ上の結論がすべて載ります。pizza オントロジーでは、このモジュールは 1,345 個の公理のうち 238 個です。この実行では 2,583 件の差分が見つかりましたが、失われた結論は一つもありませんでした。

`onto_conservative_check` は同じ仕組みを使って、一つの質問に答えます。これらの公理を追加すると、オントロジーがすでに使っている名前についての帰結が変わるか、という質問です。詳しくは[決定 0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md) を参照してください。

### そのほかのインストール方法

このイメージは linux/amd64 用だけなので、Apple シリコンの Mac ではエミュレーションで動きます。サーバーは stdin/stdout で通信するため、`-i` フラグは外さないでください。手元のファイルをサーバーに見せるには、フォルダーをマウントする必要があります。

```bash
docker run --rm -i --platform linux/amd64 -v "$PWD:/work" -w /work ghcr.io/fabio-rovai/open-ontologies:latest serve
```

ソースからビルドするには、Rust 1.89 以降が必要です。リポジトリをクローンしてビルドします。

```bash
git clone https://github.com/fabio-rovai/open-ontologies.git && cd open-ontologies
cargo build --release --features embeddings,plugins,sql
```

PyPI の Python パッケージ `open-ontologies-lite` は、Oxigraph エンジンへの軽量なブリッジで、MCP サーバーも含まれています。Rust のインストールは不要です。

```bash
pip install open-ontologies-lite
```

`serve` は、stdin と stdout を介して JSON-RPC サーバーとして動く MCP サーバーを起動します。ターミナルで起動すると止まったように見えますが、これはクライアントの動作を待っているためです。ターミナルで作業するときは、ほかのコマンドを使ってください。

### ほかのクライアントを接続する

macOS で Claude Desktop を使うには、次のブロックを `~/Library/Application Support/Claude/claude_desktop_config.json` に追加し、Claude Desktop を再起動します。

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

Cursor、Windsurf、Zed、VS Code については [docs/quickstart.md](docs/quickstart.md) を参照してください。

## スターの推移

<a href="https://star-history.com/#fabio-rovai/open-ontologies&Date">
  <img src="https://api.star-history.com/svg?repos=fabio-rovai/open-ontologies&type=Date" alt="スターの推移" width="600">
</a>
