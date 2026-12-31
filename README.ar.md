<!-- mcp-name: io.github.fabio-rovai/open-ontologies -->

<div dir="rtl">

<p align="center">
  <img src="docs/assets/pixel-intro.webp" alt="Open Ontologies" width="480">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>يقرأ Open Ontologies مستنداتك ويحوّلها إلى رسم معرفي يستطيع وكيل الذكاء الاصطناعي الخاص بك أن يثق به.</strong><br>
  تحتفظ كل حقيقة في الرسم بجملتها من المستند الأصلي، وإذا اختلف مستندان على حقيقة ما، فسترى كليهما.<br>
  إنه ملف تنفيذي واحد مكتوب بلغة Rust، ويُوزَّع بموجب ترخيص MIT. يمكنك استخدامه من Claude Code أو Claude Desktop أو Cursor أو سطر الأوامر.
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
      <img alt="مستودع اليوم الرائج على GitHub" src="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending">
    </picture>
  </a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <strong>العربية</strong>
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><b>تحتاج إلى دعم للمؤسسات؟ tesseractsemantics.com</b></a><br>
  <sub>المحرك مرخّص بـ MIT وسيبقى MIT. المنصة هي النسخة المستضافة من المحرك.</sub>
</p>

---

## التثبيت

هذه عملية تثبيت بسيطة. ستحتاج إلى تنزيل ملف واحد لنظام تشغيلك (macOS أو Linux أو Windows)، وهذا كل شيء.

</div>

```bash
# macOS (Apple silicon or Intel)
curl -L -o open-ontologies "https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-$(uname -m | sed s/arm64/aarch64/)-apple-darwin"
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/

# Linux (x86_64)
curl -L -o open-ontologies https://github.com/fabio-rovai/open-ontologies/releases/latest/download/open-ontologies-x86_64-unknown-linux-gnu
chmod +x open-ontologies && sudo mv open-ontologies /usr/local/bin/
```

<div dir="rtl">

لتثبيت Open Ontologies على Windows، نزّل `open-ontologies-x86_64-pc-windows-msvc.exe` من أحدث إصدار (انظر [docs/windows.md](docs/windows.md) للتفاصيل). أما Docker والبناء من المصدر وحزمة Python فيأتي شرحها في الأسفل، في القسم المخصص لمهندسي الأنطولوجيا.

## اقرأ مستنداتك الخاصة

هذه أداة بسيطة توجّهها إلى مجلد فيه ملفات PDF أو ملفات Word أو صفحات ويب أو Markdown أو نصوص. نحتفظ بالحقيقة فقط عندما تكون جملتها موجودة فعلًا في المستند، ونخزّن تلك الجملة مع الحقيقة.

### من Claude Code، دون مفتاح

لا تحتاج إلى مفتاح API في Claude Code لأن وكيلك أنت هو من يقرأ المعلومات. لاستخدام الخادم، أضفه بالأمر أدناه، ثم اطلب من Claude أن يقرأ مجلدًا ويسرد التناقضات.

</div>

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

```text
Read the documents in ./docs with open-ontologies and list any contradictions.
```

<div dir="rtl">

يقرأ الوكيل النص ويقترح الحقائق. يتحقق المحرك من كل اقتباس مقابل المستند ولا يحفظ إلا الحقيقة التي يستطيع التحقق منها، ويُسقط أي حقيقة لا يجد اقتباسها في المستند. لـ Claude Desktop وCursor والعملاء الآخرين، انظر [docs/quickstart.md](docs/quickstart.md).

### من سطر الأوامر

لاستخدامه من سطر الأوامر، ستحتاج إلى نموذج يقرأ به. يمكنك استخدام أي نقطة نهاية متوافقة مع OpenAI (مثل OpenAI، أو Ollama محلي، أو خادمك الخاص). تضبط العنوان واسم النموذج، ثم تشغّل `read` على مجلد.

</div>

```bash
export ONTO_LLM_BASE_URL=http://localhost:11434/v1   # a local Ollama; leave it unset to use OPENAI_API_KEY
export ONTO_LLM_MODEL=qwen2.5:14b                     # any model your endpoint serves
open-ontologies read ./docs
```

طُبع الناتج أدناه على المستندات النموذجية الخمسة في `tests/fixtures/documents-heldout`. حُذفت أسطر التقدّم وقائمة المستندات ومسار المخزن.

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

<div dir="rtl">

يطبع أمر `read` ملخصًا قصيرًا أولًا، ثم يسرد كل تناقض بين المستندات، مع الجملة من كل مستند، وما عدّه الشيء نفسه، ثم الحقائق التي أسقطناها وسبب إسقاطها.

## ما التالي

- بعد تشغيل `read`، شغّل `open-ontologies conflicts` في أي وقت لترى التناقضات مرة أخرى.
- يمكنك استخدام مخططك الخاص مع خيار `--ontology`. لن نحتفظ إلا بالحقائق التي تستخدم مصطلحاته.
- لحفظ الرسم في ملف تستطيع أي أداة RDF فتحه، أضف ببساطة `--out graph.ttl` إلى الأمر.
- في Claude Code، بمجرد أن يصبح الرسم في المخزن، يمكنك أن تسأل وكيلك أسئلة عنه في الجلسة نفسها، وسيستعلم المخزن نيابةً عنك.
- يتحقق هذا المحرك أيضًا من الصحة، ويستدل، ويضع خططًا للتغييرات على الأنطولوجيات. يُرجى الاطلاع على [docs/tool-reference.md](docs/tool-reference.md) للحصول على قائمة شاملة بكل الأدوات.

## لماذا يمكنك الوثوق به

أولًا، الرسم [RDF](https://www.w3.org/RDF/) عادي، وهو معيار الويب للبيانات المترابطة، ما يعني أن أي أداة تستطيع قراءته. ثانيًا، يمكنك إضافة مخطط بلغة [OWL](https://www.w3.org/OWL/) أو قواعد بلغة [SHACL](https://www.w3.org/TR/shacl/)، ويُلزم المحرك الحقائق بها. ثالثًا، يقدّم محرك الاستدلال شهادة لكل نتيجة، ويفحصها مدقق منفصل مُبرهَن في Lean 4، فلا تضطر إلى الوثوق بالمحرك.

## لمهندسي الأنطولوجيا

بقية هذه الصفحة موجهة لمن يعملون منكم بالفعل مع الأنطولوجيات. وهي تقدم لمحة موجزة عن محرك الاستدلال وشهاداته وكيف يمكنك فحصها.

<p align="center">
  <a href="docs/assets/knowledge-graph.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.svg" alt="رسم متحرك لـ ies-core.ttl. يؤكد شخص الحواف الرمادية، ويستنتج المحرك الحواف الخضراء، ويفحص Lean 4 الشهادة الواحدة التي تغطيها كلها. ثم تقرأ أربعة مبرهنات البنود نفسها، ويُعامَل ما تبلغ عنه كرأي. يظهر سطر مزوَّر باللون الأحمر ويرفضه المدقق. وأخيرًا، يُرفض سؤال لا معنى له في هذا الملف قبل أن يُطرح." width="100%"></a>
</p>

### شاهد المحرك وهو يعمل

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="طرفية تشغّل مدقق شهادات Lean بينما يضيء رسم للموردين بجانبها: ثلاث حواف مؤكَّدة باللون الرمادي، وثلاث حواف مستنتَجة باللون الأخضر يقبلها المدقق، ثم نتيجة واحدة مزوَّرة والمدقق نفسه يرفضها باللون الأحمر" width="940">
</p>

في العرض التجريبي، تدخل ثلاث ثلاثيات وتخرج ثلاث. يؤكد شخص فقط أن `ex:Northwind` في ولاية قضائية خاضعة لعقوبات، ويستنتج المحرك أنها تحتاج إلى عناية واجبة معززة. يستطيع أي شخص التحقق من الاشتقاق دون أن يثق بالمحرك، أو بالنموذج الذي كتب الأنطولوجيا، أو بالشخص الذي قدّم التأكيد.

في نهاية العرض، يزوّر أحدهم النتيجة ويُبقي المقدمات. فيرفضها المدقق ويسمّي القاعدة. تعرض الطرفية مخرجات `oo-horn` حقيقية لـ [`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier)، ويفشل اختبار إذا اختلف الرسم المتحرك والمدقق.

### ببرهان وبدونه

سيعطيك محرك استدلال عادي الإجابة نفسها. نحن نعطيك شهادة فيها أسماء القواعد والمقدمات، ومدققًا لا يشارك المحرك أي شيفرة. إذا كان في المحرك خلل أو عدّل أحدهم المخرجات، فسيرفض المدقق الإجابة، ويخرج برمز 1، ويسمّي السطر والقاعدة.

عندما تجيب الأداة بأن شيئًا ما غير قابل للإشباع، فلا ضمان لصحة الإجابة، والأداة تقول ذلك. إذا كانت إحدى القواعد قاعدتك، فسيقول الحكم إنه يعتمد على قاعدتك، ويتحقق اختبار من ذلك. كل ما تقيسه الأداة موسوم بأنه «مقاس»، ولن يُوسم رأي مبرهن أبدًا وكأن المدقق قبله.

### ما تفعله الأداة

| القدرة | ما تحصل عليه |
| --- | --- |
| قراءة المستندات | حقائق من PDF وWord وHTML وMarkdown والنصوص، كل منها مع الجملة التي جاءت منها، والتناقضات بين المستندات |
| الاستدلال على OWL وRDFS | استنتاجات مُجسَّدة وشهادة اشتقاق يقبلها مدقق مُتحقق منه |
| الاستدلال الكامل في OWL 2 DL | التصنيف والاتساق وقابلية الإشباع بلغة Rust ومن دون JVM. في 808 ملفًا من ORE 2015 أنهاها هو وHermiT، لا توجد علاقة صنف فرعي ولا صنف غير قابل للإشباع يناقضها HermiT |
| معرفة سبب عدم قابلية صنف للإشباع | أصغر مجموعات المسلّمات التي تسببه، وأي الأصناف هي السبب الجذري وأيها مشتق منها، وتقرير HTML في ملف واحد |
| استخدام قواعدك الخاصة | تُقيَّم قواعد SWRL أو RIF Core أو جداول Horn الخاصة بك، ويسجل الحكم أنها قواعدك |
| التحقق مقابل SHACL | تقرير من مقيّم قيس مقابل مجموعة اختبارات W3C |
| السؤال إن كان شيء قابلًا للإشباع | نموذج منتهٍ أعيد تشغيله والتحقق منه |
| السؤال إن كان شيء غير متسق | دحض عندما يمكن اعتماده، وإلا فرأي المحرك، موسوم كرأي |
| استرجاع شريحة لـ RAG | ما إذا كانت الشريحة لا تزال تستلزم كل ادعاء، بشهادة واحدة لكل ادعاء |
| تغيير أنطولوجيا في الإنتاج | خطة، نطاق التأثير، درجة المخاطرة، IRIs مقفلة، تطبيق، مراقبة، انحراف، تراجع |
| تحميل بيانات مهيكلة | CSV وJSON وXML وYAML وXLSX وParquet وPostgreSQL وDuckDB إلى RDF |
| تسليم المشكلة إلى مبرهن | TPTP وCLIF وSMT-LIB وLADR من ترجمة واحدة، مع عدد لما لا تستطيع تصديره |
| استخدامه من مساعد ذكاء اصطناعي | خادم MCP لـ Claude وCursor والعملاء الآخرين |

### شغّل المدقق بنفسك

الملفات الثلاثة موجودة في المستودع. ستحتاج إلى استنساخ المستودع وتثبيت سلسلة أدوات Lean 4 (باستخدام [elan](https://github.com/leanprover/elan))، وستتمكن من تشغيل المدقق. المخرجات أدناه مقتطعة إلى الحقول المهمة.

</div>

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

<div dir="rtl">

يجري التشغيل الثالث الاستنتاج نفسه الذي يجريه التشغيل الأول، لكن إحدى قواعده قاعدتك، لذا لا تستطيع الشهادة أن تعامل تلك القاعدة إلا كافتراض، ولهذا يختلف حكم الشهادة.

</div>

```mermaid
flowchart LR
  E["Untrusted engine<br/>Rust, or the pure-Python one"] -->|certificate| C["Verified checker<br/>core Lean 4"]
  I["Isabelle/HOL<br/>independent second kernel"] -.->|same bytes| C
  C -->|built-in rules| A["entailed"]
  C -->|your rules| B["entailed_under_supplied_rules"]
  C -->|forged| X["refused, exit 1"]
```

<div dir="rtl">

### شغّله على أنطولوجياك

جرّبه على ملف تكتبه بنفسك (سيستغرق الأمر نحو دقيقة). ستحتاج إلى الملف التنفيذي `open-ontologies` وإلى مجلد `lean` من نسخة مستنسخة لإجراء الفحص.

</div>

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

<div dir="rtl">

هذا مثال بسيط على كيفية اشتقاق محركات استدلال RDFS ثلاثيات من مجموعة معطاة من الثلاثيات. الثلاثيات الناتجة هي: الكوب قهوة، والكوب مشروب، والإسبريسو صنف فرعي من المشروب. المجلد الذي يتركه التشغيل خلفه هو نفسه المجلد الذي يقرأه المدقق.

</div>

```bash
cd open-ontologies/lean        # the lean folder of your clone
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

<div dir="rtl">

الآن اكذب على المدقق بالإبقاء على المقدمات وتزوير نتيجة واحدة، بحيث تقول إن الكوب بيرة.

</div>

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

<div dir="rtl">

لا يرضى المدقق بالتزوير. فهو يخرج برمز 1 ويعطي رقم السطر السيئ، والقاعدة، والمقدمات، لترى أنها لا تدعم النتيجة.

### ما يحتويه البرهان

البرهان ملفان مفصولان بعلامات جدولة، 1.3 KB إجمالًا للتشغيل أعلاه. الملف الأول، `asserted.tsv`، يحتوي ادعاءاتك.

</div>

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

<div dir="rtl">

الملف الثاني، `derivations.tsv`، يحتوي سطرًا لكل خطوة في عملية الاشتقاق، ويعرض القاعدة، والنتيجة، والمقدمات التي أدت إلى النتيجة.

</div>

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Drink>
```

<div dir="rtl">

هذا هو البرهان كله. تستطيع التحقق منه دون اتصال، بلا نموذج ولا مورّد. يقرأ المدقق البرهان سطرًا سطرًا، ويتحقق من أن كل نتيجة مشتقة من المقدمات الموجودة في سطرها، وأن كل مقدمة إما جاءت من سطر أسبق أو كانت مؤكَّدة. للمدقق نظرية سلامة، `OOCert.certificate_sound`.

### من يفحص الشهادة، ومتى

الشهادة مجرد ملف، لذا يستطيع من يملكها أن يفحصها. قد يكون من يفحصها أنت عند كل تشغيل، أو مراجعًا في CI، أو مدققًا ماليًا بعد أشهر، أو وكيلًا آخر قبل أن يتصرف بناءً على ادعاء.

لا يبث المحرك شيئًا ولا يتصل بأي خادم خارجي أبدًا، ولا يلتقي المحرك والمدقق إلا عبر ملفات على القرص. سيحتاج مدقق خارجي في العام المقبل إلى الملفين وبناء Lean، لا إلى نسخة عاملة من هذا البرنامج.

تحتوي هذه الشهادة على بصمة للتأكيدات التي قدّمها التشغيل. تُسجَّل البصمة في `asserted.sha256`، بجانب الملفين الآخرين. يستطيع أي شخص لديه المخزن أن يشغّل `open-ontologies certificate-check` على المجلد. سيحسب هذا البصمة نفسها من المخزن ويبلغ إن كانت البصمتان متفقتين.

</div>

```bash
open-ontologies --data-dir /tmp/oo-demo/store certificate-check /tmp/oo-demo/cert
```

<div dir="rtl">

البصمة وسيلة لربط شهادة ببايتات، لا بحالة عالم. إذا تغيّر مخزن ثم عاد كما كان، فستبقى له الإجابة نفسها. [القرار 0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md) هو النسخة على مستوى الأنواع من هذا. وما زلنا نعمل على ذلك.

يكتب أمر `reason` استنتاجاته في المخزن افتراضيًا. إذا وجد فحص بعد ذلك ثلاثيات أكثر مما تسرده الشهادة، فسيبلغ عن ذلك كسبب مرجّح. ولا يقول إنه رسم مختلف إلا عندما يحمل المخزن ثلاثية لم يستنتجها التشغيل.

في غياب وضع تخزين محدد، تُخزَّن البيانات في الذاكرة، ما لم تضبط `OPEN_ONTOLOGIES_STORAGE_MODE=persistent`. إذا شغّلت تحميلًا ثم استدلالًا منفصلًا، فستبدأ من مخزن فارغ ولن تعتمد شيئًا. ستنبّهك الأداة إلى ذلك، لكن التحذير سهل الفوات. ودون خيار `--data-dir`، سيكتب العرض التجريبي في `~/.open-ontologies`، بجانب عملك الحقيقي.

[docs/decisions](docs/decisions/) تسرد القواعد التي وراء هذا وما كشفته.

### ثلاثة ادعاءات كانت تؤخذ على الثقة

![ثلاثة ادعاءات، كل منها مفحوص مقابل تشغيل حقيقي للمحرك](docs/assets/certified-claims.svg)

يذكر الربط المتقاطع نوع مطابقة، ولم يكن شيء يتحقق منه. يستدل المحرك على كل جانب على حدة، ويقارن ما يستلزمه كل جانب عبر الربط، ويبلغ أضيق نوع مطابقة تدعمه الأدلة. إذا لم تدعم الاستلزامات `exactMatch`، يخفّض التقرير درجتها مع ذكر السبب، ويسرد كل مصطلح يتركه الربط المتقاطع، بصيغة SSSOM صالحة.

لا يقارن الفحص إلا موضع مصطلحين في هرميتيهما، لا معنى هذين المصطلحين. وهذا يعني أنه يُحسن دحض نوع مطابقة، لكنه لا يستطيع أبدًا جعل نوع مطابقة أقوى. قد تلاحظ أن مصطلحين شقيقين تحت الأب المربوط نفسه يبدوان متطابقين. يُشار إلى الأب المفقود بأنه «فجوة»، والسطر الذي لا شيء فيه للمقارنة لا يُعتمد.

`crosswalk-probe` إجراء أشد صرامة. فهو يحمل الادعاءات المترجمة إلى الأنطولوجيا الهدف ويستدل مجددًا. التصادم هو أن يناقض الهدف شيئًا جلبه الربط، وعلى شخص أن يحلّه.

إذا قال رسم واحد إن الطيور تطير، وإن البطاريق طيور، وإن البطاريق لا تطير، فالرسم غير متسق وسيجد المحرك تصادمًا. في هذه الأداة، كل سياق وحدة تستدل بنفسها. وتُعد الحقيقة صحيحة في كل مكان عندما تستلزمها k من n وحدة.

`oo-matcert` نظام يعيد حساب ضرب المصفوفات من التعريف ويقبله بنظرية، للأعداد الصحيحة فقط. فحص Freivalds بديل أرخص، لكنه لا يعطي إلا احتمالًا، لذا يُبلَّغ عنه كرأي مع حده. الفاصلة العائمة تبلغ تسامحًا، لأن برهانًا على الأعداد الحقيقية لا يقول شيئًا عن IEEE-754.

</div>

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

<div dir="rtl">

### ما تبرهنه الأداة

| تسأل | تحصل على | فُحص مقابل |
| --- | --- | --- |
| ما يستلزمه OWL هذا | شهادة اشتقاق | `OOCert.certificate_sound` |
| ما يتبع وفق قواعدي | شهادة يقول حكمها إنها تعتمد على قواعدك | `OOCert.horn_certificate_sound` |
| هل هذا قابل للإشباع | نموذج منتهٍ | `Dl.satisfiable_of_checkModel` |
| هل نموذج الحلّال أصيل | النموذج، أعيد تشغيله | `Fol.satisfiable_of_check` |
| هل هذا غير متسق | دحض | `OOCert.refutation_sound` |
| هل تناسب هذه البيانات الأشكال | تقرير تحقق | `Shacl.validate_spec` |
| هل ما زالت شريحة استرجاع تدعم الإجابة | نتيجة حفاظ لكل ادعاء | `OOCert.certificate_sound` |

ينبغي ألا يكون هدف شريحة الاسترجاع تغطية 100%، بل أن تكون الشريحة كافية لاسترجاع المعلومات التي تحتاجها. إذا كانت لديك شريحة استرجاع تغطي 99% من بياناتك، فقد تفقد إحدى الثلاثيات التي تحتاجها، بينما تستطيع شريحة أصغر بتغطية 60% أن تحتفظ بكل الادعاءات المهمة. ما تريده هو الحفاظ على الاستلزام. ولهذه الشرائح تقرره الأداة، بشهادة واحدة لكل ادعاء، و[القرار 0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md) يشرح لماذا.

تحسب الدالة `onto_module_extract` وحدة محلية نحوية على توقيع. الوحدة المحلية مجموعة فرعية من الأنطولوجيا الكاملة تحفظ كل استلزامات الأنطولوجيا الكاملة على تلك المصطلحات. هذه نظرية لـ Cuenca Grau وآخرين (JAIR 31, 2008)، ولا يوجد فحص آلي لها في [lean/](lean/).

يسرد التقرير كل النتائج على التوقيع التي تفوتها هذه الوحدة. هذه الوحدة 238 من 1,345 بديهية في أنطولوجيا البيتزا. وجد التشغيل 2,583 اختلافًا، ولم يكن أي من هذه الاختلافات نتيجة مفقودة.

يستخدم `onto_conservative_check` الآلية نفسها للإجابة عن سؤال واحد: هل إضافة هذه البديهيات تغيّر أي عاقبة على الأسماء التي استخدمتها الأنطولوجيا أصلًا؟ [القرار 0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md) فيه التفاصيل.

### طرق أخرى للتثبيت

هذه الصورة متاحة لـ linux/amd64 فقط، لذا تعمل عبر المحاكاة على Mac بمعالج Apple silicon. ستحتاج إلى الإبقاء على الراية `-i`، لأن الخادم سيتواصل معك عبر stdin/stdout، وستحتاج إلى تركيب مجلد إن أردت أن يرى ملفاتك.

</div>

```bash
docker run --rm -i --platform linux/amd64 -v "$PWD:/work" -w /work ghcr.io/fabio-rovai/open-ontologies:latest serve
```

<div dir="rtl">

للبناء من المصدر ستحتاج إلى Rust 1.89 أو أحدث. استنسخ المستودع وابنه.

</div>

```bash
git clone https://github.com/fabio-rovai/open-ontologies.git && cd open-ontologies
cargo build --release --features embeddings,plugins,sql
```

<div dir="rtl">

حزمة Python `open-ontologies-lite` على PyPI جسر أخف إلى محرك Oxigraph، ويتضمن خادم MCP. ليس من الضروري أن يكون Rust مثبتًا.

</div>

```bash
pip install open-ontologies-lite
```

<div dir="rtl">

يبدأ `serve` خادم MCP يعمل كخادم JSON-RPC عبر stdin وstdout. إذا بدأته في طرفية، فسيبدو وكأنه علّق، لأنه ينتظر عميلًا ليفعل شيئًا. يمكنك استخدام الأوامر الأخرى للعمل من طرفية.

### ربط عملاء آخرين

لاستخدام Claude Desktop على macOS، ستحتاج إلى إضافة الكتلة التالية إلى `~/Library/Application Support/Claude/claude_desktop_config.json` ثم إعادة تشغيل Claude Desktop.

</div>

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

<div dir="rtl">

لـ Cursor وWindsurf وZed وVS Code، انظر [docs/quickstart.md](docs/quickstart.md).

## النجوم

<a href="https://star-history.com/#fabio-rovai/open-ontologies&Date">
  <img src="https://api.star-history.com/svg?repos=fabio-rovai/open-ontologies&type=Date" alt="سجل النجوم" width="600">
</a>

</div>
