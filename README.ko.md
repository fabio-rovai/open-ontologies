<p align="center">
  <img src="docs/assets/logo.png" alt="Open Ontologies" width="170">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>운영 중인 온톨로지의 변경을 계획하세요. 적용하기 전에 모든 귀결을 확인하세요.<br>
  그리고 검토자에게 여러분을 믿지 않고도 직접 검사할 수 있는 증명을 건네세요.</strong><br>
  Open Ontologies는 Rust로 작성되었고, 실행 파일 하나로 배포됩니다.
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
  <sub>스프레드시트 하나를 넣으세요. 각 줄의 근거와 함께 온톨로지 하나를 얻습니다. 그런 다음 셀 하나를 바꾸고,
  셰이프가 오류를 찾아내는 것을 보세요. 이 페이지는 배포된 실행 파일을 그대로 실행합니다(화면은 영어와 중국어로 제공됩니다).</sub>
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><b>기업 지원이 필요하신가요? tesseractsemantics.com</b></a><br>
  <sub>엔진은 MIT이며, 앞으로도 MIT입니다. 플랫폼은 이 엔진의 호스팅 버전입니다.</sub>
</p>

---

<p align="center">
  <a href="docs/assets/knowledge-graph.ko.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.ko.svg" alt="ies-core.ttl의 애니메이션. 사람이 회색 엣지를 단언합니다. 엔진이 초록색 엣지를 도출하고, Lean 4가 그것들을 모두 담은 증명서 하나를 검사합니다. 증명기 넷이 절을 읽고 의견을 냅니다. 위조된 빨간 줄은 거부되고, 이 파일에 물을 수 없는 질문은 묻지 않은 채 돌아옵니다." width="100%"></a>
</p>

<p align="center">
  <sub><b>단언 420개, 인증 257개, 거부 1개.</b> 초록색 엣지는 엔진이 도출했습니다. 그다음 Lean 4
  검사기가 그것들을 <i>증명</i>했습니다. 증명서 하나가 257개를 모두 담고, 검사기를 한 번 실행하면 그 증명서를 받아들입니다.
  빨간 엣지는 위조된 줄입니다. 같은 검사기가 그 줄을 거부하고, exit 1로 끝내고, 규칙(rdfs11)을 지목했습니다.
  모든 숫자는 실행에서 나옵니다. 아무도 캡션에 숫자를 직접 쓰지 않습니다.</sub>
</p>

<p align="center">
  <sub>같은 실행이 이 그림의 <a href="docs/assets/knowledge-graph.ko.webp">손그림 버전</a>도 그립니다.</sub>
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/hqdm-audit.ko.svg" alt="HQDM의 두 배포 파일을 나란히 그린 그림. 왼쪽은 RDFS 판입니다: 클래스로 쓰이지만 선언된 적 없는 용어 23개는 속이 빈 빨간 고리로, 클래스가 아닌 관계를 가리키는 rdfs:range 선언 12개는 빨간 엣지로 그렸습니다. 오른쪽은 OWL 판입니다: 이 엔진이 충족 가능하다고 판정한 명명 클래스 190개와 충족 불가능하다고 판정한 39개를 빨간색으로 그렸고, HermiT가 충족 불가능하다고 하는 39개에 빨간 고리를 둘렀습니다. 같은 39개입니다." width="100%">
</p>

<p align="center">
  <sub><b>같은 장치를 다른 그룹의 파일에, 두 번 적용했습니다. HQDM은 두 파일로 배포됩니다.</b>
  <code>hqdmTop/hqdmFramework</code>는 RDFS 파일을 배포합니다. MagmaCore는 그 파일의 사본을 바이트 단위까지
  똑같이 보관합니다. <code>gchq/HQDM</code>은 OWL 파일을 배포합니다. 두 파일은 서로 다른 검사에서 실패합니다.
  RDFS 파일에는 <code>owl:</code> 용어도 서로소 공리도 없습니다. 그래서 <i>그 파일의 어떤 명명 클래스도 충족
  불가능할 수 없습니다</i>. 하지만 그 파일에는 클래스로 쓰면서 한 번도 선언하지 않은 용어가 <b>23</b>개 있습니다.
  클래스가 아닌 관계를 가리키는 <code>rdfs:range</code> 선언이 <b>12</b>개 있습니다. 끝의 밑줄 하나만 다른
  이름 쌍도 <b>13</b>개 있습니다. 그중 세 쌍은 domain과 range가 같습니다. OWL 파일은 세 검사를 모두 통과하지만,
  정합적이지 않습니다. 이 엔진의 tableaux는 명명 클래스 <b>190</b>개를 충족 가능으로 판정합니다. 같은 tableaux가
  <b>39</b>개를 충족 불가능으로 판정합니다. HermiT도 같은 <b>39</b>개를 충족 불가능하다고 하며, 이 저장소의
  어휘에서 HermiT는 의견입니다. 이 그림은 아무것도 증명하지 않으며, 증명을 주장하지도 않습니다. 테스트가 모든
  숫자를 다시 계산하고, 그 교집합도 다시 계산합니다. 출처와 방법은
  <a href="docs/assets/hqdm/PROVENANCE.md"><code>docs/assets/hqdm/PROVENANCE.md</code></a>를 읽으세요.</sub>
</p>

### 트리플 하나. 추가 없음, 삭제 없음, 영향 반경 0. 전에 없던 귀결 901개.

```
$ printf 'load base.ttl\nplan proposed.ttl\n' | open-ontologies batch -
#   the whole change:  ex:hasParent rdfs:domain ex:Person

added_classes         0
removed_classes       0
blast_radius          0 triples affected
risk_score            low
                      ────────────────────────────────────────────
conservativity        not_conservative_under_rule_table
new consequences      901          rule table owl-rl, in 0.04s
```

구조 diff의 숫자는 하나같이 이 변경이 안전하다고 말합니다. 하지만 이 변경은 그 속성을 이미 가진 모든
개체에 새 타입을 부여했습니다. **이 도구는 그 틈을 메웁니다.** 텍스트 diff는 그 틈을 보여 줄 수
없습니다. 변경은 올바른 한 줄이고, 텍스트 diff도 한 줄입니다.

**그리고 검토자에게 증명을 건네세요.** 실행은 증명서를 씁니다. 몇 달 뒤 다른 사람이 다시 검증합니다.
그 사람에게는 이 소프트웨어의 인스턴스도, 네트워크도 필요 없습니다. 명령은
`oo-cert asserted.tsv derivations.tsv`입니다. 종료 코드는 0이고, 정리 `OOCert.certificate_sound`가 그
결과를 보장합니다.

**검사기는 위조된 증명도 거부합니다.** 도출 파일에 거짓 결론을 써 넣어 보세요. 같은 검사기가 exit 1로
끝나고, 성립하지 않는 규칙을 지목합니다. 위 그림의 빨간 엣지가 바로 이것입니다. 검증을 견디는 부분은
헤드라인이 아니라 이 거부입니다.

> **이것은 온톨로지 편집기가 아닙니다.** 클래스 계층을 그리려면 Protégé를 쓰세요. Open Ontologies는
> 변경이 운영 환경에 들어가기 전에, 그 변경에 대해 실행합니다.
>
> **이 도구는 의도적으로 Terraform을 닮았습니다. 하지만 plan은 변경의 텍스트만이 아니라, 그 변경이
> 무엇을 뜻하고 무엇을 깨뜨리는지 검사합니다.** 텍스트 diff는 `git diff`이고, `git diff`는 이미
> 갖고 계십니다.

JVM이 필요 없습니다. Protégé도 필요 없습니다. 엔진은 Claude, Cursor, 그리고 그 프로토콜의 다른
클라이언트와 MCP로 통신합니다.

## 엔진이 일하는 모습

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="터미널에서 Lean 증명서 검사기가 실행되는 동안 옆의 공급업체 그래프에 불이 들어옵니다: 회색의 단언된 엣지 셋, 검사기가 받아들이는 초록색의 도출된 엣지 셋, 그리고 결론 하나를 위조하자 같은 검사기가 빨간색으로 거부합니다" width="940">
</p>

트리플 세 개가 들어가고, 트리플 세 개가 나옵니다. 사람이 단언한 것은 `ex:Northwind`가 제재 대상
관할권에 있다는 사실뿐입니다. 강화된 실사(enhanced due diligence)가 필요하다는 결론은 엔진이
*도출*했습니다. 다른 사람이 그 도출을 검사할 수 있습니다. 그 사람은 여러분도, 이 엔진도, 온톨로지를 쓴
모델도 믿을 필요가 없습니다.

마지막 몇 초를 보세요. 누군가 결론 하나를 위조하고, 두 전제는 그대로 둡니다. 같은 검사기가 그 결론을
거부하고 규칙을 지목합니다. 그 터미널의 각 줄은
[`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier)의 픽스처에 대해 `oo-horn`이 출력한
것입니다. 테스트가 검사기를 다시 실행합니다. 그림과 검사기가 일치하지 않으면 테스트가 실패합니다.

## 증명이 있을 때와 없을 때

| | 일반적인 추론기 | Open Ontologies |
| --- | --- | --- |
| 답 | `Northwind needs enhanced due diligence` | 같은 답 |
| 답이 성립하는 이유 | "추론기가 그렇다고 하니까" | 모든 규칙과 모든 전제를 밝히는 증명서 |
| 답을 검사할 수 있는 사람 | 두 번째 구현이 동의할 수 있고, 어떤 추론기는 설명을 줍니다. 어느 쪽도 검증된 검사기가 받아들이지 않습니다 | 누구나, 엔진과 코드를 공유하지 않는 검사기로 |
| 엔진에 결함이 있으면 | 두 번째 구현이 반대할 수 있습니다. 그러면 둘 중 하나가 틀렸다는 것만 압니다 | 검사기가 답을 거부합니다, exit 1 |
| 누군가 출력을 편집하면 | 편집을 찾아낼 수 없습니다 | 검사기가 거부하고, 해당 줄과 규칙을 지목합니다 |
| 규칙이 표준이 아니라 여러분의 것이면 | 보고서가 같습니다 | 다른 판정어가 나오고, 테스트가 그 단어를 지킵니다 |
| 감사인이 받는 것 | 스크린샷 | 감사인이 다시 검사할 수 있는 파일 |
| 충족 불가능 답에 대한 보장 | 단언됨 | **없음, 그리고 도구가 그렇게 말합니다** |

도구가 어떤 속성을 측정하면, 도구는 *측정함*이라고 말합니다. 증명기가 의견을 내면, 그 의견은 결코
검사기의 어휘를 쓰지 않습니다. [도구가 증명하는 것과 증명하지 않는 것](#도구가-증명하는-것)을 읽으세요.

## 도구가 하는 일

| 기능 | 얻는 것 |
| --- | --- |
| OWL과 RDFS로 추론 | 실체화된 추론 결과, **그리고** 증명된 검사기가 받아들이는 도출 증명서 |
| 직접 만든 규칙 사용 | SWRL, RIF Core 또는 Horn 테이블을 평가하고, 규칙이 여러분의 것이었다고 말하는 판정어를 붙입니다 |
| SHACL로 검증 | W3C 테스트 모음에 대한 측정치를 갖춘 평가기의 보고서. 성공했다는 단언이 아닙니다 |
| 충족 가능한지 묻기 | 예라는 답만이 아니라, 재생하고 검사한 유한 모델 |
| 비일관적인지 묻기 | 인증할 수 있으면 반박을, 없으면 엔진의 정직한 의견을 |
| RAG용 슬라이스 검색 | 주장마다 함의 보존 여부. 커버리지가 99%여도 중요한 트리플 하나를 잃을 수 있기 때문입니다 |
| 운영 중인 온톨로지 변경 | plan, 영향 반경, 위험 점수, 잠긴 IRI, apply, monitor, drift, rollback |
| 실제 데이터 적재 | CSV, JSON, XML, YAML, XLSX, Parquet, PostgreSQL, DuckDB를 RDF로 |
| 증명기에 문제 넘기기 | 한 번의 번역으로 TPTP, CLIF, SMT-LIB, LADR. 내보낼 수 없는 것은 이름을 밝히고 개수를 셉니다 |
| 어시스턴트에서 작업 | MCP 서버. Claude나 Cursor가 대화 안에서 전부를 다룹니다 |

## 검사기를 직접 실행하기

저장소에 세 파일이 들어 있습니다. 출력에는 중요한 필드만 남겼습니다.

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

세 번째 줄이 중요합니다. 추론은 같습니다. 하지만 규칙 하나는 여러분이 썼습니다. 그래서 그 규칙은
증명서가 확립하는 사실이 아니라, 증명서가 지니고 다니는 가정입니다. 판정어가 바뀝니다. 그 단어가 더
이상 바뀌지 않으면 테스트가 실패합니다.

```mermaid
flowchart LR
  E["Untrusted engine<br/>Rust, or the pure-Python one"] -->|certificate| C["Verified checker<br/>core Lean 4"]
  I["Isabelle/HOL<br/>independent second kernel"] -.->|same bytes| C
  C -->|built-in rules| A["entailed"]
  C -->|your rules| B["entailed_under_supplied_rules"]
  C -->|forged| X["refused, exit 1"]
```

## 여러분의 온톨로지에서 도구 실행하기

저장소는 그 픽스처들을 함께 배포합니다. 이제 직접 쓴 파일로 같은 단계를 밟아 보세요. 1분이면 됩니다.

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

트리플 세 개가 들어가고, 트리플 세 개가 나옵니다. 컵은 Coffee입니다. 컵은 Drink입니다. Espresso는
Drink의 하위 클래스입니다. 어떤 RDFS 추론기도 이 정도는 합니다. 차이는 실행이 써 낸 디렉터리에 있습니다.

```bash
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

이제 검사기에게 거짓말을 해 보세요. 전제는 그대로 두고, 결론 하나를 위조합니다. 위조된 결론은 컵이
Beer라고 말합니다:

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

종료 코드는 1입니다. 출력은 잘못된 줄의 번호를 알려 줍니다. 규칙을 지목합니다. 전제도 보여 주므로,
그 전제가 결론을 뒷받침하지 않는다는 것을 직접 확인할 수 있습니다.

### 증명에 담긴 것

증명은 탭으로 구분한 파일 두 개입니다. 위 실행에서 두 파일은 1.3 KB입니다. `asserted.tsv`에는
여러분의 주장이 들어 있습니다:

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

`derivations.tsv`에는 단계마다 한 줄이 있습니다. 각 줄은 규칙, 결론, 그 결론의 전제를 차례로 적습니다.

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Coffee>          <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
```

이것이 증명의 전부입니다. 모델도, 네트워크도, 벤더도 필요 없습니다.

검사기는 각 줄을 읽습니다. 줄마다, 그 줄이 지목하는 규칙에 따라 그 줄의 전제에서 결론을 다시
도출합니다. 그다음 각 전제가 단언된 것이거나 **앞선** 줄이 결론으로 낸 것인지 확인합니다. 이런 검사기는
누구나 쓸 수 있습니다. 이 검사기에는 건전성 정리가 있습니다.

### 누가 언제 증명서를 검사하는가

증명서는 파일입니다. 그래서 파일을 가진 사람이 원하는 때에 언제든 검사할 수 있습니다.

| 누가 | 언제 | 무엇을 실행하는가 |
| --- | --- | --- |
| 루프 안의 여러분 | 매 실행마다, 답을 믿기 전에 | 추론기 옆에서 `lake exe oo-cert` |
| 검토자 | 변경이 들어올 때 | CI에서 같은 명령을, 실행이 써 낸 산출물에 대해 |
| 몇 달 뒤의 감사인 | 엔진이 한참 바뀐 뒤 | 같은 명령을, 보관된 파일에 대해 |
| 다른 에이전트 | 믿지 않는 에이전트에게서 주장을 받았을 때 | 같은 명령을, 그 주장에 따라 행동하기 전에 |

도구는 아무것도 스트리밍하지 않고, 어떤 본사 서버도 호출하지 않습니다. 엔진과 검사기는 디스크 위의
바이트를 공유할 뿐, 프로토콜은 공유하지 않습니다. 그래서 마지막 두 행이 가능합니다. 내년에 주장을
검사하는 감사인에게는 두 파일과 Lean 빌드만 있으면 됩니다. 그 감사인에게는 이 소프트웨어의 인스턴스가
필요 없습니다.

증명서는 실행이 사용한 단언들의 다이제스트를 기록합니다. 그 다이제스트는 다른 두 파일 옆의
`asserted.sha256` 파일에 있습니다. 스토어를 가진 사람은 `certificate-check <dir>`를 실행합니다. 이
명령은 다이제스트를 읽고, 스토어에서 같은 다이제스트를 계산하고, 둘이 일치하는지 보고합니다.

그 답에는 한계가 있고, 명령은 그 한계를 밝힙니다. 다이제스트는 증명서를 바이트에 묶습니다. 세계의
상태에 묶지는 않습니다. 바뀌었다가 원래대로 돌아온 스토어는 같은 답을 냅니다. 이 작업의 타입 수준
형태는 [결정 0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md)이며, 그 작업은 아직
열려 있습니다.

한 가지 경우는 설명이 필요합니다. 곧 마주치게 되기 때문입니다. `reason`은 기본적으로 추론 결과를
스토어에 씁니다. 그런 실행 뒤에 검사하면, 증명서에 적힌 것보다 많은 트리플이 스토어에서 발견됩니다.
보고서는 그 원인을 밝히며, 스토어를 다른 그래프라고 부르지 않습니다. 스토어의 트리플이 그 실행의
결론이 아닐 때에만 *다른 그래프*라고 말합니다.

기본값 두 가지가 문제를 일으킬 수 있습니다. 첫째, `OPEN_ONTOLOGIES_STORAGE_MODE=persistent`를 설정하지
않으면 저장소는 메모리에만 있습니다. 그래서 `load` 다음의 `reason`은 빈 스토어에서 시작하고, 아무것도
인증하지 않습니다. 도구가 경고를 주지만 놓치기 쉽습니다. 둘째, `--data-dir`는 환경 변수가 아니라
플래그입니다. 그래서 그 플래그 없이 하는 시연은 실제 작업 옆인 `~/.open-ontologies`에 씁니다.

이 작업 뒤의 규율에는 비용이 들고, 그 규율은 비용만큼의 값을 해 왔습니다:
[규칙이 무엇이고, 각 규칙이 무엇을 잡아냈는지](docs/decisions/).

## 한때 신뢰에만 기대던 세 가지 주장

![세 가지 주장, 각각 실제 실행과 대조해 검사함](docs/assets/certified-claims.ko.svg)

대응표(crosswalk)는 매칭 유형을 적습니다. 그 적힌 내용을 검사하는 것은 아무것도 없었습니다. 이제 엔진은 양쪽을 각각 따로 추론합니다. 매핑 자체를 거쳐, 양쪽이 무엇을 함의하는지 비교합니다. 그런 다음 증거가 뒷받침하는 가장 엄격한 매칭 유형을 보고합니다.

함의가 뒷받침하지 않는 `exactMatch`는 하향되어 돌아옵니다. 보고서는 이유를 밝힙니다. 대응표가 담지 않은 모든 용어도 밝힙니다. 대부분의 대응표 파일에서 사라지는 것이 바로 이 두 번째 목록입니다. 출력은 유효한 SSSOM이므로, 지금 쓰시는 도구가 오늘 바로 읽습니다.

이 검사는 두 용어가 각자의 계층에서 어디에 있는지를 비교합니다. 용어의 의미를 비교하지는 않습니다. 매핑된 같은 부모 아래의 두 형제 용어는 이 검사에 똑같아 보입니다. 그래서 매칭 유형을 반박할 수는 있어도, 주장을 더 강하게 만들지는 않습니다. 매핑이 담지 않은 부모는 빈틈이며, 보고서가 그 이름을 밝힙니다. 비교할 것이 없는 행은 그렇다고 말하고, 인증되지 않습니다.

하향보다 더 날카로운 질문도 있습니다. 엔진은 번역된 주장을 대상 쪽으로 옮겨 다시 추론합니다. 충돌이 생기면, 매핑이 옮겨 온 것을 대상 쪽이 부정한다는 뜻입니다. 그것은 불일치이며, 사람이 결정해야 합니다. `crosswalk-probe`로 실행하세요.

맥락은 서로 어긋날 수 있습니다. 새는 납니다. 펭귄은 새이고, 펭귄은 날지 못합니다. 둘을 함께 담은 그래프 하나는 비일관적이며, 이 엔진은 그 충돌을 찾아냅니다. 그 대신 모듈마다 따로 추론합니다. 모듈 n개 중 k개가 어떤 사실을 함의하면, 그 사실은 "어디서나 참"이 됩니다.

숫자도 이제 증명서를 지닐 수 있습니다. `oo-matcert`는 행렬 곱을 정의대로 다시 계산합니다. 받아들일 때 `MatCert.mul_of_check`를 출력합니다. 정수만 다루며, 그것이 이 문장이 성립하는 조건입니다. Freivalds는 비용이 적고 확률을 주므로, 경계값을 함께 출력하는 의견으로 남습니다. 부동소수점은 허용 오차를 보고합니다. 실수에 대한 증명은 IEEE-754에 대해 아무것도 말해 주지 않기 때문입니다.

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

## 도구가 증명하는 것

| 묻는 것 | 돌려받는 것 | 대조하는 정리 |
| --- | --- | --- |
| OWL로 추론 | 도출 증명서 | `OOCert.certificate_sound` |
| 직접 쓴 규칙으로 추론 | 증명서, 그리고 다른 판정어 | `OOCert.horn_certificate_sound` |
| 이것은 충족 가능한가 | 유한 모델 | `Dl.satisfiable_of_checkModel` |
| 솔버의 모델은 진짜인가 | 재생한 모델 | `Fol.satisfiable_of_check` |
| 이것은 비일관적인가 | 반박 | `OOCert.refutation_sound` |
| 이 데이터는 셰이프에 맞는가 | 검증 보고서 | `Shacl.validate_spec` |
| 검색 슬라이스가 여전히 답을 뒷받침하는가 | 주장별 보존 여부 | `OOCert.certificate_sound` |

커버리지가 99%인 검색 슬라이스도 답에 필요한 트리플 하나를 잃을 수 있습니다. 커버리지가 60%인 슬라이스가
중요한 주장을 모두 지킬 수도 있습니다. 커버리지는 대리 지표이고, 슬라이스가 커질수록 올라갑니다.

그래서 커버리지로 튜닝한 검색기는 올바른 트리플이 아니라 더 많이 가져오는 법을 배웁니다. 원하는 속성은
함의 보존입니다. 여기서는 도구가 그 속성을 판정할 수 있고, 주장마다 증명서를 하나씩 줍니다.
[결정 0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md)을 보세요.

손실을 측정하는 것은 차선의 답입니다. 최선의 답은 아무것도 잃을 수 없는 부분집합입니다.
`onto_module_extract`가 그런 부분집합을 계산합니다. 시그니처에 대한 구문적 지역성(locality) 모듈을
계산합니다. 그 용어들에 대한 전체 온톨로지의 모든 함의는 부분집합의 함의이기도 합니다.

그 보장은 Cuenca Grau, Horrocks, Kazakov, Sattler의 정리입니다(JAIR 31, 2008). 도구는 그 정리를 인용할
뿐이며, 여기서 기계가 그 정리를 검사하지는 않습니다. [lean/](lean/) 아래의 어떤 파일도 지역성을 다루지
않으며, 보고서는 정확히 그렇게 말합니다.

보고서는 이 프로젝트의 정리를 하나도 내세우지 않습니다. 대신 측정치를 제시합니다. 온톨로지와 모듈을
각각 고정점까지 추론합니다. 그런 다음 모듈이 닿지 않는 시그니처 위의 결론을 모두 보고합니다. 이
저장소의 pizza 온톨로지에서 모듈은 공리 1,345개 중 238개입니다.

그 실행에서 차이 2,583개 가운데 잃은 결론은 0개였습니다. `onto_conservative_check`는 같은 장치를 수명
주기에 씁니다. 이 명령은 한 가지 질문에 답합니다: 이 공리들을 추가하면, 온톨로지가 이미 쓰던 이름들에
대한 귀결이 하나라도 바뀌는가?
[결정 0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md)을 보세요.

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

Intel macOS, 네이티브 Windows, 그 밖의 시스템은 [docs/quickstart.md](docs/quickstart.md)와
[docs/windows.md](docs/windows.md)를 읽으세요.

Docker 이미지는 linux/amd64 전용이므로, Apple silicon에서는
`docker run --rm -i --platform linux/amd64 ghcr.io/fabio-rovai/open-ontologies:latest`로 에뮬레이션해
실행하세요.

`serve` 명령은 MCP 서버를 시작합니다. 그 서버는 stdin과 stdout으로 JSON-RPC를 주고받습니다. 그래서
시작하면 클라이언트를 기다리는 동안 멈춘 것처럼 보입니다. 이것은 올바른 동작입니다. 터미널에서는 대신
CLI 하위 명령을 쓰세요. 예: `open-ontologies validate <file.ttl>`.

## Claude에 도구 연결하기

Claude Code는 `~/.claude/settings.json`에, Claude Desktop은
`~/Library/Application Support/Claude/claude_desktop_config.json`에 이 블록을 추가하세요:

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

클라이언트를 다시 시작하면 `onto_*` 도구를 쓸 수 있습니다. Cursor, Windsurf, Zed, VS Code는
[docs/quickstart.md](docs/quickstart.md)를 읽으세요.

## 스타

<a href="https://star-history.com/#fabio-rovai/open-ontologies&Date">
  <img src="https://api.star-history.com/svg?repos=fabio-rovai/open-ontologies&type=Date" alt="스타 기록" width="600">
</a>

## 상자에 든 것

**루프 하나:** 변경을 `plan`하고, 변경을 `apply`하고, `drift`를 지켜보고, 엔진이 도출한 것을
`certify`하고, 변경이 틀렸으면 `rollback`합니다. 이 루프가 이 첫 페이지의 전부이며, 이 도구의 목적입니다.

나머지 부분은 각자의 문서와 코드를 갖고 있습니다. 정렬(alignment), 임베딩, PDDL 계획, 임상 대응표,
플러그인 마켓플레이스, CIVeX입니다. [docs/tool-reference.md](docs/tool-reference.md)가 이것들을 한 번
나열하며, 이 페이지는 나열하지 않습니다. 기능 목록이 길다고 논증이 되지는 않습니다.

일부 도구는 선택적 Cargo 기능이 필요하며, 그 기능 없이는 오류를 돌려줍니다. 도구 넷은 `embeddings`가,
둘은 `plugins`가, 둘은 `postgres` 또는 `duckdb`가 필요합니다. 릴리스 실행 파일에는 `embeddings`와
`plugins`가 있으므로, `postgres` 또는 `duckdb`가 필요한 두 도구만 빠져 있습니다. GHCR 이미지에는
`postgres`와 `duckdb`를 켜는 `sql`도 있어서, 여덟 도구를 모두 담고 있습니다.

Python 패키지 `open-ontologies-lite`도 이제 추론합니다. 순수 Python으로 추론하며, Rust 툴체인이 필요
없습니다. 같은 Lean 실행 파일이 그 증명서를 검사합니다. 이 패키지는 두 번째 엔진입니다. 그 엔진을 믿지
않아도 잃는 것이 없습니다. 보증은 처음부터 엔진에 있지 않았기 때문입니다.

`tools/horn_differential.py`는 저장소의 모든 RDF 문서에 대해 두 엔진과 Lean 검사기를 실행합니다. **두
엔진은 독립적이지 않습니다.** 같은 규칙 테이블에 같은 알고리즘을 돌리며, Python 쪽 주석은 Rust 코드를
파일과 줄 단위로 인용합니다. 그래서 두 엔진의 일치는 옮겨 적다 생긴 오류에 대해서는 강한 반증이지만,
W3C 규칙을 둘이 똑같이 잘못 읽었을 가능성에 대해서는 거의 증거가 되지 않습니다. 독립적인 쪽은 Lean
검사기입니다. 도구는 실행할 때마다 일치 개수 옆에 이 단서를 출력합니다.
[docs/lean-certificates.md](docs/lean-certificates.md#known-limitations)도 이 단서를 한계로 밝힙니다.

이 부분들과 함께, 저장소에는 표준 온톨로지 33개의 마켓플레이스, 임상 대응표, 의미 임베딩, 계보(lineage)
감사 기록이 있습니다. 가상화된 온톨로지 트리, AI 채팅 패널, Protégé 스타일의 인스펙터를 갖춘 데스크톱
Studio도 있습니다. JVM도, Protégé도 필요 없습니다.

## 문서

| 주제 | 링크 |
| --- | --- |
| 빠른 시작 | [docs/quickstart.md](docs/quickstart.md) |
| 아키텍처 | [docs/architecture.md](docs/architecture.md) |
| 도출 증명서와 Lean 검사기 | [docs/lean-certificates.md](docs/lean-certificates.md) |
| 결론이 어떤 공리에 기대는지, 그리고 출처 반환(provenance semiring) | [docs/explanation.md](docs/explanation.md) |
| Lean 증명이 Rust에 대해 가정하는 것 | [docs/trusted-computing-base.md](docs/trusted-computing-base.md) |
| Rust와 Lean 경계의 Aeneas: 무엇을 증명하고, 비용이 얼마인가 | [docs/aeneas-boundary.md](docs/aeneas-boundary.md) |
| 초록색 CI 체크가 실행한 게이트 | [docs/ci-gates.md](docs/ci-gates.md) |
| 1차 논리 내보내기, TPTP와 Common Logic | [docs/first-order-export.md](docs/first-order-export.md) |
| 각 추론 시스템, 그리고 프로젝트가 그것을 쓰거나 거부한 이유 | [docs/reasoning-systems-inventory.md](docs/reasoning-systems-inventory.md) |
| 설계 결정, 파일마다 규칙 하나 | [docs/decisions/](docs/decisions/) |
| SHIQ 추론 | [docs/reasoning.md](docs/reasoning.md) |
| 스키마 정렬 | [docs/alignment.md](docs/alignment.md) |
| 데이터 파이프라인 | [docs/data-pipeline.md](docs/data-pipeline.md) |
| 온톨로지 수명 주기 | [docs/lifecycle.md](docs/lifecycle.md) |
| 지역성 모듈과 보존적 확장 | [docs/modules-and-conservativity.md](docs/modules-and-conservativity.md) |
| 의미 임베딩 | [docs/embeddings.md](docs/embeddings.md) |
| 임상 대응표 | [docs/clinical.md](docs/clinical.md) |
| IES 지원 | [생태계](docs/ies-ecosystem.md) · [정렬](docs/ies-alignment.md) · [SPARQL 예제](docs/ies-examples.md) |
| 벤치마크 | [docs/benchmarks.md](docs/benchmarks.md) |
| 결정성과 정정된 결과 | [docs/determinism.md](docs/determinism.md) |
| Windows | [docs/windows.md](docs/windows.md) |
| 기여하기 | [CONTRIBUTING.md](CONTRIBUTING.md) |

## 팀을 위한 Open Ontologies

이 저장소의 엔진은 MIT 라이선스이며, 그 라이선스를 유지합니다. 엔진은 증거를 둘 곳을 주지 않습니다.
증명서를 보관할 곳이 필요합니다. 온톨로지의 모든 변경을 배포 전에 검토해야 합니다. 몇 달 뒤에도 설치
없이 답을 다시 검사할 수 있는 감사인이 필요합니다.

저희는 그 목적으로 [**tesseractsemantics.com**](https://tesseractsemantics.com)을 만들고 있습니다.
온톨로지가 낸 틀린 답에 비용이 따른다면, 대화해 볼 가치가 있습니다.

<p align="center">
  <a href="https://tesseractsemantics.com"><b>tesseractsemantics.com &rarr;</b></a>
</p>

## 기술 스택

Rust edition 2024, 실행 파일 하나, JVM 없음. RDF와 SPARQL 1.1에는 Oxigraph 0.5. streamable HTTP 위의
MCP에는 `rmcp`. 상태, 계보, 피드백에는 SQLite. 검사기에는 Lean 4 v4.33.1, 핵심 Lean만, Mathlib 없음.

Studio에는 Tauri 2, React 19, Tailwind 4를 씁니다. 전체 표는
[docs/architecture.md](docs/architecture.md)에 있습니다.

## 인용

- **Open Ontologies: Tool-Augmented Ontology Engineering with Stable Matching Alignment.** Fabio
  Rovai, 2026. [arXiv:2605.09184](https://arxiv.org/abs/2605.09184)
- **CIVeX: Causal Intervention Verification for Language Agents.** Fabio Rovai, 2026.
  [arXiv:2605.09168](https://arxiv.org/abs/2605.09168)

[`CITATION.cff`](CITATION.cff)에 기계가 읽을 수 있는 메타데이터가 있습니다. GitHub의 "Cite this
repository" 버튼도 이 파일로 동작합니다.

## 이 페이지의 언어

영어 페이지는 ASD-STE100 Simplified Technical English의 작성 규칙을 따릅니다. 이 페이지는 그 페이지의
한국어판이며, 내용이 같습니다: 같은 절, 같은 그림, 같은 숫자.

세 그림 모두 같은 생성기가 만든 한국어판이 있습니다: `knowledge-graph.ko.svg`, `hqdm-audit.ko.svg`,
`certified-claims.ko.svg`. 첫 그림 아래에 링크된 손그림 애니메이션 `knowledge-graph.ko.webp`는 같은
실행이 쓴 `knowledge-graph.ko.scene.json`으로 그렸습니다. 그림 속 숫자는 번역에서 오지 않습니다. 실행
결과에서 계산된 뒤 번역된 문장에 채워지므로, 한국어판은 데이터가 뒷받침하지 않는 숫자를 말할 수
없습니다. `tests/readme_simplified_english_test.rs`는 이 페이지가 영어 페이지와 구조가 같기를 요구합니다.

## 라이선스

MIT. [Fabio Rovai](https://github.com/fabio-rovai)가 [Tesseract Semantics](https://tesseractsemantics.com)에서
이 프로젝트를 유지 관리합니다. 이 프로젝트가 유용하다면
[GitHub Sponsors](https://github.com/sponsors/fabio-rovai)로 후원하실 수 있습니다.
