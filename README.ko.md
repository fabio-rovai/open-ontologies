<!-- mcp-name: io.github.fabio-rovai/open-ontologies -->

<p align="center">
  <img src="docs/assets/pixel-intro.webp" alt="Open Ontologies" width="480">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>Open Ontologies는 문서를 읽어 AI 에이전트가 믿을 수 있는 지식 그래프로 만듭니다.</strong><br>
  그래프의 모든 사실은 원본 문서에 있던 문장을 그대로 간직하며, 어떤 사실을 두고 두 문서의 내용이 서로 다르면 양쪽을 모두 볼 수 있습니다.<br>
  Rust로 작성된 단일 실행 파일이며, MIT 라이선스로 배포됩니다. Claude Code, Claude Desktop, Cursor 또는 명령줄에서 사용할 수 있습니다.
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
      <img alt="GitHub 트렌딩 오늘의 저장소" src="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending">
    </picture>
  </a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <strong>한국어</strong> · <a href="README.ja.md">日本語</a> · <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><b>기업 지원이 필요하신가요? tesseractsemantics.com</b></a><br>
  <sub>엔진은 MIT 라이선스이고, 앞으로도 계속 MIT입니다. 플랫폼은 이 엔진을 호스팅해 제공하는 버전입니다.</sub>
</p>

---

## 설치

설치 과정은 간단합니다. 운영체제(macOS, Linux 또는 Windows)에 맞는 파일 하나만 내려받으면 끝입니다.

```bash
# macOS (Apple silicon or Intel)
curl -L -o open-ontologies "https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-$(uname -m | sed s/arm64/aarch64/)-apple-darwin"
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/

# Linux (x86_64)
curl -L -o open-ontologies https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-x86_64-unknown-linux-gnu
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/
```

Windows에 Open Ontologies를 설치하려면 최신 릴리스에서 `open-ontologies-x86_64-pc-windows-msvc.exe`를 내려받으세요(자세한 내용은 [docs/windows.md](docs/windows.md) 참고). Docker, 소스에서 빌드하기, Python 패키지는 아래쪽의 온톨로지 엔지니어를 위한 섹션에서 다룹니다.

## 내 문서 읽기

이것은 PDF, Word 파일, 웹 페이지, Markdown 또는 텍스트가 들어 있는 폴더를 지정하기만 하면 되는 간단한 도구입니다. 사실은 그 문장이 실제로 문서에 있을 때에만 남기고, 그 문장을 사실과 함께 저장합니다.

### Claude Code에서, 키 없이

Claude Code에서는 여러분의 에이전트가 직접 내용을 읽으므로 API 키가 필요 없습니다. 서버를 사용하려면 아래 명령으로 추가한 다음, Claude에게 폴더를 읽고 모순을 나열해 달라고 요청하세요.

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

```text
Read the documents in ./docs with open-ontologies and list any contradictions.
```

에이전트는 텍스트를 읽고 사실을 제안합니다. 엔진은 각 인용문을 문서와 대조해 검증할 수 있는 사실만 저장하고, 문서에서 인용문을 찾을 수 없는 사실은 버립니다. Claude Desktop, Cursor와 그 밖의 클라이언트는 [docs/quickstart.md](docs/quickstart.md)를 참고하세요.

### 명령줄에서

명령줄에서 사용하려면 문서를 읽을 모델이 필요합니다. OpenAI 호환 엔드포인트라면 무엇이든 쓸 수 있습니다(OpenAI, 로컬 Ollama, 직접 운영하는 서버 등). 주소와 모델 이름을 설정한 다음, 폴더에 대해 `read`를 실행하세요.

```bash
export ONTO_LLM_BASE_URL=http://localhost:11434/v1   # a local Ollama; leave it unset to use OPENAI_API_KEY
export ONTO_LLM_MODEL=qwen2.5:14b                     # any model your endpoint serves
open-ontologies read ./docs
```

아래 출력은 `tests/fixtures/documents-heldout`에 있는 다섯 개의 예시 문서에서 출력된 것입니다. 진행 상황 줄, 문서 목록, 스토어 경로는 생략했습니다.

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

`read` 명령은 먼저 짧은 요약을 출력한 다음, 문서 사이의 각 모순을 각 문서의 문장과 함께 나열하고, 같은 것으로 처리한 표현과 이름, 그리고 버린 사실과 그 이유를 나열합니다.

## 다음 단계

- `read`를 실행한 뒤에는 언제든 `open-ontologies conflicts`를 실행하면 모순을 다시 볼 수 있습니다.
- `--ontology` 옵션으로 직접 만든 스키마를 사용할 수 있습니다. 그러면 그 스키마의 용어를 사용하는 사실만 남깁니다.
- 어떤 RDF 도구로도 열 수 있는 파일로 그래프를 저장하려면 명령에 `--out graph.ttl`만 추가하면 됩니다.
- Claude Code에서는 그래프가 스토어에 들어가면 같은 세션에서 에이전트에게 그래프에 관해 질문할 수 있고, 에이전트가 대신 스토어에 질의합니다.
- 이 엔진은 검증과 추론도 하고, 온톨로지 변경 계획도 세웁니다. 전체 도구 목록은 [docs/tool-reference.md](docs/tool-reference.md)를 참고하세요.

## 믿을 수 있는 이유

첫째, 그래프는 연결 데이터(linked data)의 웹 표준인 평범한 [RDF](https://www.w3.org/RDF/)이므로 어떤 도구로도 읽을 수 있습니다. 둘째, [OWL](https://www.w3.org/OWL/)로 스키마를, [SHACL](https://www.w3.org/TR/shacl/)로 규칙을 추가할 수 있으며, 엔진은 사실이 그 스키마와 규칙을 지키게 합니다. 셋째, 추론기는 결론마다 증명서를 내놓고, Lean 4로 증명된 별도의 검사기가 그 증명서를 검사하므로 엔진을 믿을 필요가 없습니다.

## 온톨로지 엔지니어를 위한 내용

이 페이지의 나머지 부분은 이미 온톨로지를 다루고 있는 분들을 위한 것입니다. 추론기와 추론기가 내는 증명서, 그리고 그 증명서를 검사하는 방법을 간단히 소개합니다.

<p align="center">
  <a href="docs/assets/knowledge-graph.ko.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.ko.svg" alt="ies-core.ttl 애니메이션. 회색 엣지는 사람이 단언한 것이고, 초록색 엣지는 엔진이 도출한 것입니다. Lean 4는 이 엣지 전체를 담은 증명서 한 장을 검사합니다. 이어서 증명기 네 개도 같은 절(clause)을 읽지만, 이들의 결과는 참고 의견으로만 다룹니다. 위조된 줄은 빨간색으로 표시되고 검사기에서 걸러집니다. 마지막으로, 이 파일에 맞지 않는 질문은 묻기도 전에 거절됩니다." width="100%"></a>
</p>

### 엔진이 작동하는 모습

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="터미널에서 Lean 증명서 검사기가 돌아가는 동안 옆의 공급업체 그래프가 차례로 밝아집니다. 먼저 단언된 회색 엣지 세 개, 이어서 검사기가 받아들인 초록색 도출 엣지 세 개가 나타나고, 마지막에 누군가 결론 하나를 위조하자 같은 검사기가 이를 거부하며 빨간색으로 표시합니다" width="940">
</p>

데모에서는 트리플 세 개가 들어가고 세 개가 나옵니다. 사람은 `ex:Northwind`가 제재 대상 관할권에 있다는 것만 단언하고, 강화된 실사(enhanced due diligence)가 필요하다는 결론은 엔진이 도출합니다. 엔진도, 온톨로지를 작성한 모델도, 단언한 사람도 믿을 필요 없이 누구나 이 도출을 검사할 수 있습니다.

데모 마지막에 누군가 전제는 그대로 둔 채 결론을 위조합니다. 검사기는 이를 거부하고 해당 규칙을 짚어 냅니다. 터미널에 나오는 것은 [`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier)에 대한 실제 `oo-horn` 출력이며, 애니메이션과 검사기 결과가 어긋나면 테스트가 실패합니다.

### 증명이 있을 때와 없을 때

일반적인 추론기도 같은 답을 내놓을 것입니다. 저희는 규칙과 전제의 이름을 담은 증명서와, 엔진과 코드를 전혀 공유하지 않는 검사기를 드립니다. 엔진에 버그가 있거나 누군가 출력을 고치면, 검사기는 답을 거부하고 1로 종료하며 해당 줄과 규칙을 알려 줍니다.

도구가 어떤 것이 충족 불가능하다고 답할 때는 그 답이 맞다는 보장이 없으며, 도구도 그렇다고 밝힙니다. 규칙 중 하나를 직접 작성했다면 판정에 여러분의 규칙에 의존한다는 내용이 들어가고, 실제로 그런지 테스트가 확인합니다. 도구가 측정한 값에는 모두 "측정값"이라는 표시가 붙고, 증명기의 의견이 검사기를 통과한 것처럼 표시되는 일은 결코 없습니다.

### 이 도구로 할 수 있는 일

| 기능 | 제공 내용 |
| --- | --- |
| 문서 읽기 | PDF, Word, HTML, Markdown, 텍스트에서 가져온 사실과 각 사실이 나온 문장, 그리고 문서 사이의 모순 |
| OWL과 RDFS 추론 | 실체화된 추론 결과와 검증된 검사기로 확인할 수 있는 도출 증명서 |
| 완전한 OWL 2 DL 추론 | JVM 없이 Rust로 하는 분류, 일관성, 충족 가능성 검사. ORE 2015에서 HermiT와 함께 끝까지 실행된 808개 파일에서 HermiT와 어긋나는 하위 클래스 관계나 충족 불가능한 클래스가 없음 |
| 클래스가 충족 불가능한 이유 찾기 | 원인이 되는 가장 작은 공리 집합, 근본 원인인 클래스와 거기서 파생된 클래스, 그리고 파일 하나로 된 HTML 보고서 |
| 직접 만든 규칙 사용 | SWRL, RIF Core, Horn 테이블로 작성한 규칙을 평가하고, 사용자가 제공한 규칙이라는 점을 판정 결과에 남깁니다 |
| SHACL 검증 | W3C 테스트 모음으로 검증 수준을 실측한 평가기가 보고서를 만듭니다 |
| 충족 가능한지 확인 | 재현하고 검사까지 마친 유한 모델 |
| 모순이 있는지 확인 | 인증 가능한 반박이 있으면 그것을 내놓고, 없으면 엔진의 판단을 '의견'으로 명시해 내놓습니다 |
| RAG용 슬라이스 검색 | 슬라이스가 여전히 각 주장을 함의하는지 여부, 주장마다 증명서 하나 |
| 운영 중인 온톨로지 변경 | 계획(plan), 영향 범위, 위험 점수, IRI 잠금, 적용(apply), 모니터링, 드리프트 감지, 롤백 |
| 구조화된 데이터 적재 | CSV, JSON, XML, YAML, XLSX, Parquet, PostgreSQL, DuckDB를 RDF로 변환 |
| 증명기에 문제 넘기기 | 한 번 번역하면 TPTP, CLIF, SMT-LIB, LADR이 모두 나오고, 내보내지 못한 부분의 개수도 알려 줍니다 |
| AI 어시스턴트에서 사용 | Claude, Cursor와 그 밖의 클라이언트를 위한 MCP 서버 |

### 검사기를 직접 실행하기

세 파일은 저장소에 들어 있습니다. 저장소를 클론하고 Lean 4 툴체인을 설치하면([elan](https://github.com/leanprover/elan) 사용) 검사기를 실행할 수 있습니다. 아래 출력은 관련 있는 필드만 남겨 줄였습니다.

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

세 번째 실행은 첫 번째 실행과 같은 추론을 하지만 규칙 하나가 여러분이 작성한 것이므로, 증명서는 그 규칙을 가정으로만 다룰 수 있습니다. 그래서 증명서의 판정이 달라집니다.

```mermaid
flowchart LR
  E["Untrusted engine<br/>Rust, or the pure-Python one"] -->|certificate| C["Verified checker<br/>core Lean 4"]
  I["Isabelle/HOL<br/>independent second kernel"] -.->|same bytes| C
  C -->|built-in rules| A["entailed"]
  C -->|your rules| B["entailed_under_supplied_rules"]
  C -->|forged| X["refused, exit 1"]
```

### 내 온톨로지로 실행해 보기

직접 작성한 파일로 한번 해 보세요(1분 정도 걸립니다). 검사를 하려면 `open-ontologies` 실행 파일과, 클론한 저장소의 `lean` 폴더가 필요합니다.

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

이것은 RDFS 추론기가 주어진 트리플 집합에서 트리플을 도출하는 방식을 보여 주는 간단한 예입니다. 나오는 트리플은 다음과 같습니다. 컵은 Coffee이고, 컵은 Drink이며, Espresso는 Drink의 하위 클래스입니다. 이번 실행이 남긴 디렉터리가 바로 검사기가 읽는 디렉터리입니다.

```bash
cd open-ontologies/lean        # the lean folder of your clone
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

이제 검사기를 속여 봅시다. 전제는 그대로 두고 결론 하나만 위조해, 컵이 Beer라는 결론을 만들어 봅니다.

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

검사기는 이 위조를 달가워하지 않습니다. 종료 코드 1로 끝나고 잘못된 줄의 번호, 규칙, 전제를 알려 주므로, 그 전제가 결론을 뒷받침하지 않는다는 것을 직접 확인할 수 있습니다.

### 증명에 담긴 것

증명은 탭으로 구분된 파일 두 개이고, 위 실행에서는 합쳐서 1.3 KB입니다. 첫 번째 파일인 `asserted.tsv`에는 여러분의 주장이 담겨 있습니다.

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

두 번째 파일인 `derivations.tsv`에는 도출 과정의 단계마다 한 줄씩, 규칙과 결론, 그리고 그 결론으로 이어진 전제가 적혀 있습니다.

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Drink>
```

이것이 증명의 전부입니다. 모델이나 벤더 없이 오프라인으로 검사할 수 있습니다. 검사기는 증명을 한 줄씩 읽으면서, 각 결론이 그 줄의 전제에서 도출되는지, 그리고 각 전제가 앞선 줄에서 나온 것이거나 단언된 것인지 확인합니다. 이 검사기에는 건전성 정리 `OOCert.certificate_sound`가 있습니다.

### 누가 언제 증명서를 검사하는가

증명서는 그저 파일이므로, 가진 사람이라면 누구든 검사할 수 있습니다. 실행할 때마다 여러분이 직접 검사할 수도 있고, CI의 리뷰어, 몇 달 뒤의 감사인, 또는 어떤 주장에 따라 움직이기 전의 다른 에이전트가 검사할 수도 있습니다.

엔진은 아무것도 외부로 스트리밍하지 않고 외부 서버와 통신하지도 않으며, 엔진과 검사기는 디스크 위의 파일로만 만납니다. 내년의 감사인에게 필요한 것은 두 파일과 Lean 빌드이지, 실행 중인 이 소프트웨어가 아닙니다.

이 증명서에는 실행에서 이루어진 단언의 다이제스트가 들어 있습니다. 다이제스트는 다른 두 파일 옆의 `asserted.sha256`에 기록됩니다. 스토어를 가진 사람은 누구나 그 디렉터리에 대해 `open-ontologies certificate-check`를 실행할 수 있습니다. 이 명령은 스토어에서 같은 다이제스트를 계산하고 둘이 일치하는지 알려 줍니다.

```bash
open-ontologies --data-dir /tmp/oo-demo/store certificate-check /tmp/oo-demo/cert
```

다이제스트는 증명서를 실제 세계의 상태가 아니라 바이트열에 묶는 방법입니다. 스토어가 바뀌었다가 원래대로 돌아오면 결과는 여전히 같습니다. [결정 0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md)은 이것을 타입 수준에서 다룬 버전입니다. 이 부분은 아직 작업 중입니다.

`reason` 명령은 기본적으로 추론 결과를 스토어에 기록합니다. 그 뒤 검사에서 증명서에 나열된 것보다 많은 트리플이 발견되면, 검사는 이를 유력한 원인으로 보고합니다. 스토어에 이번 실행이 결론 내리지 않은 트리플이 있을 때에만 다른 그래프라고 판정합니다.

`OPEN_ONTOLOGIES_STORAGE_MODE=persistent`를 설정해 저장 모드를 지정하지 않는 한, 데이터는 메모리에 저장됩니다. load를 실행한 다음 reason을 따로 실행하면 빈 스토어에서 시작하게 되어 아무것도 인증하지 못합니다. 도구가 이를 알려 주기는 하지만, 경고를 놓치기 쉽습니다. `--data-dir` 옵션이 없으면 데모는 실제 작업이 있는 `~/.open-ontologies`에 기록합니다.

[docs/decisions](docs/decisions/)에는 이 동작의 바탕이 되는 규칙과 그 규칙이 잡아낸 문제가 정리되어 있습니다.

### 예전에는 믿고 넘어가야 했던 세 가지 주장

![세 가지 주장을 엔진으로 실제 실행해 각각 검사한 결과](docs/assets/certified-claims.ko.svg)

대응표(crosswalk)에는 매칭 유형이 적혀 있지만, 예전에는 그것을 검사하는 장치가 없었습니다. 엔진은 양쪽을 따로 추론하고, 매핑을 거쳐 각 쪽이 무엇을 함의하는지 비교한 뒤, 증거가 뒷받침하는 가장 엄격한 매칭 유형을 보고합니다. 함의가 `exactMatch`를 뒷받침하지 않으면, 보고서는 그 이유와 함께 매칭 유형을 낮추고 대응표에서 빠진 용어를 모두 나열하며, 이를 유효한 SSSOM으로 내놓습니다.

이 검사는 두 용어가 각자의 계층에서 어디에 놓이는지만 비교할 뿐, 그 용어의 의미는 비교하지 않습니다. 그래서 매칭 유형을 반박하는 데는 효과적이지만, 매칭 유형을 더 강하게 만들 수는 없습니다. 매핑된 같은 상위 용어 아래의 형제 용어 두 개가 똑같아 보일 수 있습니다. 빠진 상위 용어는 "빈틈"이라고 부르며, 비교할 내용이 없는 행은 인증되지 않습니다.

`crosswalk-probe`는 더 엄격한 절차입니다. 번역된 주장을 대상 온톨로지로 옮겨 다시 추론합니다. 충돌이란 매핑으로 들여온 내용을 대상 온톨로지가 부정하는 경우이며, 사람이 해결해야 합니다.

한 그래프에 새는 날고, 펭귄은 새이며, 펭귄은 날지 못한다고 적혀 있으면, 그 그래프는 모순이고 엔진은 충돌을 찾아냅니다. 이 도구에서 각 맥락은 따로 추론하는 모듈입니다. n개 모듈 중 k개가 어떤 사실을 함의하면 그 사실은 어디서나 참으로 간주됩니다.

`oo-matcert`는 행렬 곱을 정의대로 다시 계산하고 정리를 근거로 받아들이는 시스템이며, 정수에만 적용됩니다. Freivalds 검사는 더 저렴한 대안이지만 확률만 제공하므로, 오차 한계와 함께 '의견'으로 보고됩니다. 부동소수점 연산에는 허용 오차를 함께 보고합니다. 실수에 대한 증명이 IEEE-754 연산에 대해서는 아무것도 보장하지 못하기 때문입니다.

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

### 도구가 증명하는 것

| 질문 | 결과물 | 근거 정리 |
| --- | --- | --- |
| 이 OWL은 무엇을 함의하는가 | 도출 증명서 | `OOCert.certificate_sound` |
| 내 규칙으로는 무엇이 도출되는가 | 증명서(사용자 규칙에 의존한다는 판정 포함) | `OOCert.horn_certificate_sound` |
| 충족 가능한가 | 유한 모델 | `Dl.satisfiable_of_checkModel` |
| 솔버가 찾은 모델은 믿을 만한가 | 재현해 확인한 모델 | `Fol.satisfiable_of_check` |
| 모순이 있는가 | 반박 | `OOCert.refutation_sound` |
| 이 데이터가 셰이프에 맞는가 | 검증 보고서 | `Shacl.validate_spec` |
| 검색 슬라이스가 여전히 답을 뒷받침하는가 | 주장별 보존 결과 | `OOCert.certificate_sound` |

검색 슬라이스의 목표는 100% 커버리지가 아니라, 필요한 정보를 찾을 수 있을 만큼의 슬라이스를 확보하는 것이어야 합니다. 데이터의 99%를 커버하는 검색 슬라이스라도 필요한 트리플 하나를 잃을 수 있지만, 60%짜리 더 작은 슬라이스가 중요한 주장을 모두 지킬 수도 있습니다. 정말 필요한 것은 함의 보존입니다. 이런 슬라이스에서는 도구가 함의 보존 여부를 판정하고 주장마다 증명서를 하나씩 발급하며, 그 이유는 [결정 0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md)에서 설명합니다.

`onto_module_extract` 함수는 시그니처에 대한 구문적 지역성(locality) 모듈을 계산합니다. 지역성 모듈은 전체 온톨로지의 부분집합으로, 그 용어들에 대해 전체 온톨로지가 함의하는 내용을 모두 보존합니다. 이는 Cuenca Grau 외의 정리이며(JAIR 31, 2008), [lean/](lean/)에는 이에 대한 기계 검증이 없습니다.

보고서는 이 모듈이 놓친, 시그니처에 대한 결론을 모두 나열합니다. pizza 온톨로지에서 이 모듈은 공리 1,345개 중 238개입니다. 이 실행에서 차이 2,583개가 나왔고, 그중 잃어버린 결론은 하나도 없었습니다.

`onto_conservative_check`는 같은 기법으로 한 가지 질문에 답합니다. 이 공리들을 추가하면 온톨로지가 이미 쓰던 이름에 대한 귀결이 하나라도 바뀌는가? 자세한 내용은 [결정 0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md)에 있습니다.

### 다른 설치 방법

이 이미지는 linux/amd64용만 있으므로, Apple silicon 프로세서를 쓰는 Mac에서는 에뮬레이션으로 실행됩니다. 서버가 stdin/stdout으로 통신하므로 `-i` 플래그는 그대로 두어야 하고, 서버가 여러분의 파일을 볼 수 있게 하려면 폴더를 마운트해야 합니다.

```bash
docker run --rm -i --platform linux/amd64 -v "$PWD:/work" -w /work ghcr.io/fabio-rovai/open-ontologies:latest serve
```

소스에서 빌드하려면 Rust 1.89 이상이 필요합니다. 저장소를 클론한 뒤 빌드하세요.

```bash
git clone https://github.com/fabio-rovai/open-ontologies.git && cd open-ontologies
cargo build --release --features embeddings,plugins,sql
```

PyPI의 Python 패키지 `open-ontologies-lite`는 Oxigraph 엔진에 연결하는 더 가벼운 브리지이며, MCP 서버가 포함되어 있습니다. Rust를 설치할 필요는 없습니다.

```bash
pip install open-ontologies-lite
```

`serve`는 stdin과 stdout을 통해 JSON-RPC 서버로 동작하는 MCP 서버를 시작합니다. 터미널에서 시작하면 멈춘 것처럼 보이는데, 클라이언트가 무언가를 하기를 기다리고 있기 때문입니다. 터미널에서 작업하려면 다른 명령을 사용하세요.

### 다른 클라이언트 연결하기

macOS에서 Claude Desktop을 사용하려면 `~/Library/Application Support/Claude/claude_desktop_config.json`에 아래 블록을 추가한 다음 Claude Desktop을 다시 시작하세요.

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

Cursor, Windsurf, Zed, VS Code는 [docs/quickstart.md](docs/quickstart.md)를 참고하세요.

## GitHub 스타 추이

<a href="https://star-history.com/#fabio-rovai/open-ontologies&Date">
  <img src="https://api.star-history.com/svg?repos=fabio-rovai/open-ontologies&type=Date" alt="스타 기록" width="600">
</a>
