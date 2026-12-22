<p align="center">
  <img src="docs/assets/pixel-intro.webp" alt="Open Ontologies" width="480">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>운영 중인 온톨로지의 변경을 계획하고, 적용하기 전에 그 결과를 빠짐없이 확인하세요.<br>
  그다음 검토자에게 증명을 넘기세요. 검토자는 여러분을 신뢰할 필요 없이 직접 검증할 수 있습니다.</strong><br>
  Open Ontologies는 Rust로 작성되었고 단일 실행 파일로 배포됩니다.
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
      <img alt="GitHub 트렌딩 오늘의 저장소" src="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending">
    </picture>
  </a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <strong>한국어</strong>
</p>

<p align="center">
  <a href="https://open-ontologies-try.vercel.app/?sample=epc-sample.csv&auto=1"><img src="https://img.shields.io/badge/%E2%96%B6%20%EB%B8%8C%EB%9D%BC%EC%9A%B0%EC%A0%80%EC%97%90%EC%84%9C%20%EB%B0%94%EB%A1%9C%20%EC%8B%A4%ED%96%89%ED%95%B4%20%EB%B3%B4%EA%B8%B0-e11d48?style=for-the-badge&labelColor=e11d48&color=e11d48" alt="브라우저에서 바로 실행해 보기" height="44"></a>
</p>

<p align="center">
  <sub>스프레드시트 하나를 넣으면 온톨로지가 나오고, 모든 줄에 근거가 붙어 있습니다. 셀 하나를 바꿔 보면
  SHACL 셰이프가 오류를 잡아내는 모습을 볼 수 있습니다. 페이지의 모든 동작은 정식 배포된 실행 파일로 돌아갑니다(화면은 영어와 중국어로 제공됩니다).</sub>
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><b>기업 지원이 필요하신가요? tesseractsemantics.com</b></a><br>
  <sub>엔진은 MIT 라이선스이고, 앞으로도 계속 MIT입니다. 플랫폼은 이 엔진을 호스팅해 제공하는 버전입니다.</sub>
</p>

---

<p align="center">
  <a href="docs/assets/knowledge-graph.ko.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.ko.svg" alt="ies-core.ttl 애니메이션. 회색 엣지는 사람이 단언한 것이고, 초록색 엣지는 엔진이 도출한 것입니다. Lean 4는 이 엣지 전체를 담은 증명서 한 장을 검사합니다. 이어서 증명기 네 개도 같은 절(clause)을 읽지만, 이들의 결과는 참고 의견으로만 다룹니다. 위조된 줄은 빨간색으로 표시되고 검사기에서 걸러집니다. 마지막으로, 이 파일에 맞지 않는 질문은 묻기도 전에 거절됩니다." width="100%"></a>
</p>

## 엔진이 작동하는 모습

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="터미널에서 Lean 증명서 검사기가 돌아가는 동안 옆의 공급업체 그래프가 차례로 밝아집니다. 먼저 단언된 회색 엣지 세 개, 이어서 검사기가 받아들인 초록색 도출 엣지 세 개가 나타나고, 마지막에 누군가 결론 하나를 위조하자 같은 검사기가 이를 거부하며 빨간색으로 표시합니다" width="940">
</p>

트리플 세 개가 들어가고 세 개가 나옵니다. 사람이 단언한 것은 `ex:Northwind`가 제재 대상 관할권에 있다는 사실 하나뿐이고, 강화된 실사(enhanced due diligence)가 필요하다는 결론은 엔진이 *도출*했습니다. 이 도출 과정은 다른 사람도 검증할 수 있으며, 여러분이나 이 엔진, 심지어 온톨로지를 작성한 모델조차 믿을 필요가 없습니다.

마지막 몇 초를 눈여겨보세요. 누군가 결론 하나를 위조하지만 두 전제는 그대로 둡니다. 같은 검사기가 이를 거부하고, 어느 규칙의 단계에서 막혔는지 짚어 냅니다. 터미널에 찍힌 줄은 모두 `oo-horn`이 [`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier)의 테스트 데이터로 실제 출력한 것입니다. 테스트가 검사기를 다시 돌려서, 애니메이션과 검사기 결과가 어긋나면 실패합니다.

## 증명이 있을 때와 없을 때

| | 일반적인 추론기 | Open Ontologies |
| --- | --- | --- |
| 답 | `Northwind needs enhanced due diligence` | 같은 답 |
| 답이 성립하는 이유 | "추론기가 그렇다고 하니까" | 사용한 규칙과 전제를 하나하나 밝힌 증명서 |
| 누가 답을 검증할 수 있나 | 다른 구현이 같은 답을 낼 수도 있고 설명을 붙여 주는 추론기도 있지만, 어느 쪽도 검증된 검사기를 통과하지는 못합니다 | 누구나 가능합니다. 엔진과 코드를 전혀 공유하지 않는 검사기를 쓰면 됩니다 |
| 엔진에 버그가 있으면 | 다른 구현이 다른 답을 낼 수는 있지만, 그것만으로는 둘 중 하나가 틀렸다는 사실밖에 알 수 없습니다 | 검사기가 답을 거부하고 exit 1로 끝납니다 |
| 누군가 출력을 고치면 | 고친 곳을 찾을 방법이 없습니다 | 검사기가 거부하고, 어느 줄의 어떤 규칙인지 알려 줍니다 |
| 규칙 중 하나를 직접 작성했다면 | 보고서가 똑같아 보입니다 | 판정이 달라지며, 테스트로 이를 보장합니다 |
| 감사인이 받는 것 | 스크린샷 | 직접 다시 검증할 수 있는 파일 |
| 충족 불가능하다는 답에 대한 보장 | 주장일 뿐입니다 | **없습니다. 도구도 그렇다고 밝힙니다** |

도구가 직접 측정한 값에는 *측정값*이라는 표시가 붙습니다. 증명기의 결과는 참고용일 뿐, 검사기를 통과한 결과로 표시되지 않습니다. 자세한 내용은 [도구가 증명하는 것과 증명하지 않는 것](#도구가-증명하는-것)을 보세요.

## 이 도구로 할 수 있는 일

| 기능 | 제공 내용 |
| --- | --- |
| OWL과 RDFS 추론 | 실체화된 추론 결과와 검증된 검사기로 확인할 수 있는 도출 증명서 |
| 직접 만든 규칙 사용 | SWRL, RIF Core, Horn 테이블로 작성한 규칙을 평가하고, 사용자가 제공한 규칙이라는 점을 판정 결과에 남깁니다 |
| SHACL 검증 | W3C 테스트 모음으로 검증 수준을 실측한 평가기가 보고서를 만듭니다. 통과했다는 주장만 하지 않습니다 |
| 충족 가능한지 확인 | 재현하고 검사까지 마친 유한 모델. 단순히 "예"라고만 답하지 않습니다 |
| 모순이 있는지 확인 | 인증 가능한 반박이 있으면 그것을 내놓고, 없으면 엔진의 판단을 '의견'으로 명시해 내놓습니다 |
| RAG용 슬라이스 검색 | 주장별 함의 보존 여부. 커버리지가 99%여도 정작 중요한 트리플 하나를 놓칠 수 있기 때문입니다 |
| 운영 중인 온톨로지 변경 | 계획(plan), 영향 범위, 위험 점수, IRI 잠금, 적용(apply), 모니터링, 드리프트 감지, 롤백 |
| 실제 데이터 적재 | CSV, JSON, XML, YAML, XLSX, Parquet, PostgreSQL, DuckDB를 RDF로 변환 |
| 증명기에 문제 넘기기 | 한 번 번역하면 TPTP, CLIF, SMT-LIB, LADR이 모두 나오고, 내보내지 못한 부분은 항목과 개수를 밝힙니다 |
| AI 어시스턴트에서 사용 | MCP 서버를 제공하므로 Claude나 Cursor가 대화 중에 모든 기능을 다룰 수 있습니다 |

## 검사기를 직접 실행하기

세 파일은 저장소에 들어 있고, 아래 출력은 중요한 필드만 남겨 줄였습니다.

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

세 번째 명령을 눈여겨보세요. 추론은 같지만 규칙 하나를 직접 작성했으므로, 증명서는 그 규칙을 가정으로 담을 뿐 사실로 확정하지는 않습니다. 그래서 판정이 바뀌며, 판정이 그대로 남으면 테스트가 실패합니다.

```mermaid
flowchart LR
  E["Untrusted engine<br/>Rust, or the pure-Python one"] -->|certificate| C["Verified checker<br/>core Lean 4"]
  I["Isabelle/HOL<br/>independent second kernel"] -.->|same bytes| C
  C -->|built-in rules| A["entailed"]
  C -->|your rules| B["entailed_under_supplied_rules"]
  C -->|forged| X["refused, exit 1"]
```

## 내 온톨로지로 실행해 보기

이 테스트 데이터는 저장소에 함께 들어 있습니다. 이제 직접 작성한 파일로 같은 과정을 따라 해 보세요. 1분이면 충분합니다.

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

트리플 세 개가 들어가고 세 개가 나옵니다. 컵은 Coffee이고, 컵은 Drink이며, Espresso는 Drink의 하위 클래스라는 내용입니다. 여기까지는 어떤 RDFS 추론기도 할 수 있습니다. 차이는 이번 실행이 남긴 디렉터리에 있습니다.

```bash
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

이제 검사기를 속여 봅시다. 전제는 그대로 두고 결론 하나만 위조해, 컵이 Beer라는 결론을 만들어 봅니다.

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

종료 코드 1로 끝나고, 잘못된 줄의 번호를 알려 줍니다. 어떤 규칙인지도 짚어 주고 전제도 보여 주므로, 그 전제로는 결론이 나오지 않는다는 것을 직접 확인할 수 있습니다.

### 증명에 담긴 것

증명은 탭으로 구분된 파일 두 개이고, 위 실행에서는 합쳐서 1.3 KB입니다. `asserted.tsv`에는 입력한 단언(assertion)이 담겨 있습니다.

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

`derivations.tsv`에는 단계마다 한 줄씩, 규칙과 결론, 그리고 그 결론의 근거가 된 전제가 차례로 적혀 있습니다.

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Coffee>          <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
```

이것이 증명의 전부입니다. 검증은 오프라인으로 할 수 있고, 모델이나 벤더는 전혀 필요 없습니다.

검사기는 줄마다 그 줄에 적힌 규칙을 적용해 전제에서 결론을 다시 도출하고, 각 전제가 단언된 것이거나 **앞선** 줄에서 도출된 것인지 확인합니다. 이런 검사기는 누구나 만들 수 있습니다. 다만 이 검사기에는 건전성 정리가 있습니다.

### 누가 언제 증명서를 검사하는가

증명서는 파일이므로, 파일을 가진 사람이라면 누구든 원할 때 검사할 수 있습니다.

| 누가 | 언제 | 무엇을 실행하나 |
| --- | --- | --- |
| 개발자 본인 | 실행할 때마다, 답을 믿기 전에 | 추론기와 함께 `lake exe oo-cert` 실행 |
| 리뷰어 | 변경 사항이 병합될 때 | CI에서 같은 명령으로 이번 실행의 산출물을 검사 |
| 몇 달 뒤의 감사인 | 엔진이 한참 바뀐 뒤 | 같은 명령으로 보관해 둔 파일을 검사 |
| 다른 에이전트 | 신뢰할 수 없는 에이전트에게서 주장을 받았을 때 | 그 주장대로 움직이기 전에 같은 명령으로 검사 |

도구는 데이터를 외부로 스트리밍하지 않으며, 외부 서버와 통신하지도 않습니다. 엔진과 검사기는 디스크 위의 파일로만 만나고 둘 사이에 프로토콜은 없습니다. 표의 마지막 두 행이 가능한 것도 그 덕분입니다. 내년에 주장을 검증하려는 감사인은 두 파일과 Lean 빌드만 있으면 되고, 이 소프트웨어를 실행할 필요는 전혀 없습니다.

증명서에는 실행에 사용된 단언 데이터의 다이제스트도 남는데, 이 값은 다른 두 파일과 같은 위치의 `asserted.sha256`에 저장됩니다. 스토어에 접근 권한이 있으면 `certificate-check <dir>`를 실행해 보세요. 이 명령은 다이제스트를 읽고, 스토어에서 같은 방식으로 다이제스트를 계산한 뒤, 둘이 일치하는지 알려 줍니다.

이 결과에는 한계가 있으며, 명령 출력에도 그 한계가 명시됩니다. 다이제스트는 증명서를 특정 바이트열과 연결할 뿐 실제 세계의 상태와 연결하지는 못합니다. 따라서 스토어가 바뀌었다가 원래대로 돌아오면 결과도 똑같이 나옵니다. 이 문제를 타입 수준에서 다루는 작업은 [ADR 0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md)에 정리되어 있으며, 아직 진행 중입니다.

곧 마주치게 될 경우가 하나 있어서 짚고 넘어갑니다. `reason`은 기본적으로 추론 결과를 스토어에 기록합니다. 그래서 이렇게 실행한 뒤 검사하면, 스토어에 증명서보다 많은 트리플이 들어 있는 것을 보게 됩니다. 보고서는 트리플이 늘어난 원인을 설명할 뿐, 스토어를 다른 그래프로 판정하지 않습니다. 스토어에 이번 실행의 결론이 아닌 트리플이 있을 때에만 보고서가 *다른 그래프*로 판정합니다.

기본값 두 가지가 발목을 잡을 수 있습니다. 첫째, `OPEN_ONTOLOGIES_STORAGE_MODE=persistent`를 설정하지 않으면 스토어가 메모리에만 유지됩니다. 그래서 `load` 다음에 `reason`을 실행하면 빈 스토어에서 시작하게 되어 인증할 내용이 하나도 없습니다. 경고가 뜨기는 하지만 놓치기 쉽습니다. 둘째, `--data-dir`는 환경 변수가 아니라 플래그입니다. 그래서 이 플래그 없이 데모를 돌리면 실제 작업이 있는 `~/.open-ontologies`에 그대로 기록됩니다.

이런 규칙을 지키는 데는 품이 들지만, 그만한 값을 충분히 해 왔습니다. [docs/decisions](docs/decisions/)에 각 규칙과 그 규칙이 잡아낸 문제가 정리되어 있습니다.

## 예전에는 믿고 넘어가야 했던 세 가지 주장

![세 가지 주장을 엔진으로 실제 실행해 각각 검사한 결과](docs/assets/certified-claims.ko.svg)

대응표(crosswalk)에는 매칭 유형이 적혀 있지만, 예전에는 그것을 검사하는 장치가 없었습니다. 이제 엔진은 양쪽을 따로 추론하고, 매핑을 거쳐 서로 무엇을 함의하는지 비교합니다. 그리고 증거가 뒷받침하는 가장 엄격한 매칭 유형을 보고합니다.

함의로 뒷받침되지 않는 `exactMatch`는 그 이유와 함께 한 단계 낮은 매칭 유형으로 조정됩니다. 보고서에는 대응표에서 빠진 용어 목록도 함께 실리는데, 대부분의 대응표 파일에서 빠져 있는 것이 바로 이 목록입니다. 출력은 유효한 SSSOM이라서 지금 쓰는 도구로 바로 읽을 수 있습니다.

이 검사는 두 용어가 각자의 계층에서 어디에 놓이는지를 비교할 뿐, 의미를 비교하지는 않습니다. 그래서 매핑된 상위 용어가 같은 형제 용어끼리는 이 검사로 구별할 수 없습니다. 매칭 유형을 반박할 수는 있어도 주장을 더 강하게 만들 수는 없는 이유가 여기에 있습니다. 매핑에 부모가 빠져 있으면 보고서에 빈틈으로 표시됩니다. 비교할 내용이 없는 행은 보고서에 그 점이 기록되고, 인증되지 않습니다.

하향 조정보다 더 엄격한 검사도 있습니다. 엔진은 번역된 주장을 대상 온톨로지로 옮겨 다시 추론합니다. 여기서 충돌이 생기면 매핑으로 들여온 내용을 대상 온톨로지가 부정한다는 뜻이고, 사람이 판단해서 해결해야 합니다. 이 검사는 `crosswalk-probe`로 실행합니다.

맥락끼리 서로 어긋날 수 있습니다. 새는 날고, 펭귄은 새지만, 펭귄은 날지 못합니다. 이 둘을 한 그래프에 담으면 모순이 생기고, 엔진은 그 충돌을 찾아냅니다. 그래서 대신 모듈마다 따로 추론하게 하고, n개 모듈 중 k개가 어떤 사실을 함의하면 그 사실을 "어디서나 참"으로 봅니다.

이제 수치 결과에도 증명서를 붙일 수 있습니다. `oo-matcert`는 행렬 곱을 정의대로 다시 계산하고, 통과하면 `MatCert.mul_of_check`를 출력합니다. 이 보장은 정수에서만 성립합니다. Freivalds 검사는 비용이 더 적게 들지만 결과가 확률로만 나오므로 '의견'으로 분류되며, 오차 한계를 함께 출력합니다. 부동소수점 연산에는 허용 오차를 함께 보고합니다. 실수에 대한 증명이 IEEE-754 연산에 대해서는 아무것도 보장하지 못하기 때문입니다.

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

## 도구가 증명하는 것

| 질문 | 결과물 | 근거 정리 |
| --- | --- | --- |
| 이 OWL은 무엇을 함의하는가 | 도출 증명서 | `OOCert.certificate_sound` |
| 내 규칙으로는 무엇이 도출되는가 | 증명서(사용자 규칙에 의존한다는 판정 포함) | `OOCert.horn_certificate_sound` |
| 충족 가능한가 | 유한 모델 | `Dl.satisfiable_of_checkModel` |
| 솔버가 찾은 모델은 믿을 만한가 | 재현해 확인한 모델 | `Fol.satisfiable_of_check` |
| 모순이 있는가 | 반박 | `OOCert.refutation_sound` |
| 이 데이터가 셰이프에 맞는가 | 검증 보고서 | `Shacl.validate_spec` |
| 검색 슬라이스가 여전히 답을 뒷받침하는가 | 주장별 보존 결과 | `OOCert.certificate_sound` |

커버리지가 99%인 검색 슬라이스도 답에 필요한 트리플 하나를 놓칠 수 있고, 커버리지가 60%인 슬라이스가 중요한 주장을 모두 지킬 수도 있습니다. 커버리지는 대리 지표일 뿐이고, 슬라이스가 커지면 자연히 올라갑니다.

그래서 커버리지로 튜닝한 검색기는 트리플을 더 많이 가져오는 법을 배울 뿐, 올바른 트리플을 가져오는 법을 배우지는 않습니다. 정말 필요한 속성은 함의 보존입니다. 이런 슬라이스에서는 이 도구가 그 속성을 실제로 판정할 수 있고, 주장마다 증명서를 하나씩 발급합니다. 자세한 내용은 [ADR 0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md)을 참고하세요.

손실을 측정하는 것은 차선책입니다. 최선은 아무것도 잃지 않는 부분집합이고, `onto_module_extract`가 바로 그런 부분집합, 즉 시그니처에 대한 구문적 지역성(locality) 모듈을 계산합니다. 그 용어들에 대해서는 전체 온톨로지가 함의하는 내용을 이 부분집합도 빠짐없이 함의합니다.

이 보장의 근거는 Cuenca Grau, Horrocks, Kazakov, Sattler가 증명한 정리입니다(JAIR 31, 2008). 도구는 이 정리를 *인용*할 뿐, 이 저장소에서 기계 검증을 하지는 않습니다. [lean/](lean/) 아래에는 지역성을 다루는 파일이 하나도 없으며, 보고서도 그 점을 그대로 밝힙니다.

그래서 보고서는 이 프로젝트에서 증명한 정리를 근거로 내세우지 않습니다. 대신 측정치를 내놓습니다. 온톨로지와 모듈을 각각 고정점까지 추론한 뒤, 그 시그니처에 해당하는 결론 가운데 모듈이 도달하지 못한 것을 모두 보고합니다. 이 저장소의 pizza 온톨로지에서는 공리 1,345개 중 238개가 모듈에 들어갑니다.

이 실행에서 나온 차이는 2,583개였고, 그중 잃어버린 결론은 0개였습니다. `onto_conservative_check`는 같은 기법을 온톨로지 수명 주기 관리에 적용해 한 가지 질문에 답합니다. 이 공리들을 추가하면 온톨로지가 이미 쓰고 있던 이름에 대한 귀결이 하나라도 바뀌는가? 자세한 내용은 [ADR 0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md)을 참고하세요.

## 설치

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

Intel macOS, 네이티브 Windows, 그 밖의 시스템은 [docs/quickstart.md](docs/quickstart.md)와 [docs/windows.md](docs/windows.md)를 참고하세요.

Docker 이미지는 linux/amd64용만 있으므로, Apple silicon에서는 `docker run --rm -i --platform linux/amd64 ghcr.io/fabio-rovai/open-ontologies:latest`로 에뮬레이션해 실행하세요.

`serve` 명령은 stdin과 stdout으로 JSON-RPC를 주고받는 MCP 서버를 시작합니다. 시작하고 나면 멈춘 것처럼 보이는데, 클라이언트를 기다리는 중이라서 그렇습니다. 정상입니다. 터미널에서 쓰려면 `open-ontologies validate <file.ttl>` 같은 CLI 하위 명령을 사용하세요.

## Claude에 연결하기

Claude Code를 사용한다면 프로젝트 디렉터리에서 다음 명령을 실행하세요.

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

macOS의 Claude Desktop을 사용한다면 `~/Library/Application Support/Claude/claude_desktop_config.json`에 아래 블록을 추가하세요.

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

Claude Desktop을 다시 시작하면 `onto_*` 도구가 나타납니다. Cursor, Windsurf, Zed, VS Code는 [docs/quickstart.md](docs/quickstart.md)를 참고하세요.

## GitHub 스타 추이

<a href="https://star-history.com/#fabio-rovai/open-ontologies&Date">
  <img src="https://api.star-history.com/svg?repos=fabio-rovai/open-ontologies&type=Date" alt="스타 기록" width="600">
</a>
