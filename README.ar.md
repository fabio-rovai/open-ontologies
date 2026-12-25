<!-- mcp-name: io.github.fabio-rovai/open-ontologies -->

<div dir="rtl">

<p align="center">
  <img src="docs/assets/pixel-intro.webp" alt="Open Ontologies" width="480">
</p>

<h1 align="center">Open Ontologies</h1>

<p align="center">
  <strong>يتيح لك Open Ontologies التخطيط لتغيير في أنطولوجيا إنتاجية ورؤية كل عواقبه قبل تطبيقه.<br>
  ثم يمكنك أن تعطي المراجع برهانًا يستطيع التحقق منه دون أن يضطر إلى الوثوق بك.</strong><br>
  Open Ontologies مكتوب بلغة Rust ويُوزَّع كملف تنفيذي واحد.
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
      <img alt="GitHub Trending Repository of the Day" src="https://api.star-history.com/badge?repo=fabio-rovai/open-ontologies&type=trending">
    </picture>
  </a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <strong>العربية</strong>
</p>

<p align="center">
  <a href="https://tesseractsemantics.com"><b>تحتاج إلى دعم للمؤسسات؟ tesseractsemantics.com</b></a><br>
  <sub>المحرك مرخّص بـ MIT وسيبقى MIT. المنصة هي النسخة المستضافة من المحرك.</sub>
</p>

---

<p align="center">
  <a href="docs/assets/knowledge-graph.svg"><img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/knowledge-graph.svg" alt="An animation of ies-core.ttl. A person asserts the grey edges, the engine derives the green ones, and Lean 4 checks the single certificate that covers them all. Four provers then read the same clauses, and what they report is treated as opinion. A forged line shows up in red and the checker refuses it. Last, a question that doesn't make sense for this file is rejected before it's asked." width="100%"></a>
</p>

## شاهد المحرك وهو يعمل

<p align="center">
  <img src="https://raw.githubusercontent.com/fabio-rovai/open-ontologies/main/docs/assets/demo-certify.svg" alt="A terminal runs the Lean certificate checker while a supplier graph lights up beside it: three asserted edges in grey, three derived edges in green that the checker accepts, then one conclusion forged and the same checker refusing it in red" width="940">
</p>

في العرض التجريبي، تدخل ثلاث ثلاثيات وتخرج ثلاث. يؤكد شخص فقط أن
`ex:Northwind` في ولاية قضائية خاضعة لعقوبات. ويستنتج المحرك أنها
تحتاج إلى عناية واجبة معززة. يستطيع شخص آخر التحقق من الاستنتاج دون
أن يضطر إلى الوثوق بك أو بهذا المحرك أو بالنموذج الذي كتب الأنطولوجيا.

في الثواني الأخيرة، يزوّر أحدهم نتيجة واحدة ويترك المقدمتين كما هما
تمامًا. فيرفض المدقق نفسه النتيجة ويسمّي القاعدة. كل سطر في تلك
الطرفية هو ما طبعه `oo-horn` لملفات الاختبار في
[`tests/fixtures/horn/supplier/`](tests/fixtures/horn/supplier)، ويعيد اختبارٌ
تشغيله ويفشل إذا اختلف الرسوم المتحركة والمدقق في أي وقت.

## ببرهان وبدونه

| | محرك استدلال عادي | Open Ontologies |
| --- | --- | --- |
| الإجابة | `Northwind needs enhanced due diligence` | الإجابة نفسها |
| لماذا تصح الإجابة | «لأن محرك الاستدلال يقول ذلك» | شهادة تسمّي كل قاعدة وكل مقدمة |
| من يستطيع التحقق من الإجابة | تنفيذ آخر قد يوافق، وبعض محركات الاستدلال تشرح إجاباتها، لكن لا شيء من ذلك يمر عبر مدقق مُتحقق منه | أي شخص، باستخدام مدقق لا يشارك المحرك أي شيفرة |
| إذا كان في المحرك خلل | تنفيذ ثانٍ قد يختلف، وهذا يخبرك فقط أن أحدهما مخطئ | المدقق يرفض الإجابة، رمز خروج 1 |
| إذا عدّل أحدهم المخرجات | لا وسيلة لرصد التعديل | المدقق يرفضها ويسمّي السطر والقاعدة |
| إذا كتبت إحدى القواعد بنفسك | يبدو التقرير كما هو | يتغير الحكم، واختبار يتحقق من أنه يتغير |
| ما يحصل عليه المدقق المالي | لقطة شاشة | ملف يستطيع إعادة التحقق منه بنفسه |
| ضمان إجابة عدم القابلية للإشباع | مؤكَّد | **لا شيء، والأداة تقول ذلك** |

كل ما قاسته الأداة موسوم بأنه مقاس. رأي المبرهن لا يُوسم أبدًا وكأن
المدقق قبله. انظر [ما تبرهنه الأداة وما لا تبرهنه](#ما-تبرهنه-الأداة).

## ما تفعله الأداة

| القدرة | ما تحصل عليه |
| --- | --- |
| الاستدلال على OWL وRDFS | استنتاجات مُجسَّدة وشهادة اشتقاق يقبلها مدقق مُتحقق منه |
| استخدام قواعدك الخاصة | تُقيَّم قواعد SWRL أو RIF Core أو جداول Horn الخاصة بك، ويسجل الحكم أنها قواعدك |
| التحقق مقابل SHACL | تقرير من مقيّم قيس مقابل مجموعة اختبارات W3C |
| السؤال إن كان شيء قابلًا للإشباع | نموذج منتهٍ أعيد تشغيله والتحقق منه، بدلًا من «نعم» مجردة |
| السؤال إن كان شيء غير متسق | دحض عندما يمكن اعتماده. وإلا، رأي من المحرك موسوم كرأي |
| استرجاع شريحة لـ RAG | الحفاظ على الاستلزام لكل ادعاء، لأن تغطية 99% قد تفقد الثلاثية الوحيدة التي كانت مهمة |
| تغيير أنطولوجيا في الإنتاج | خطة، نطاق التأثير، درجة المخاطرة، IRIs مقفلة، تطبيق، مراقبة، انحراف، تراجع |
| تحميل بيانات حقيقية | CSV وJSON وXML وYAML وXLSX وParquet وPostgreSQL وDuckDB إلى RDF |
| تسليم المشكلة إلى مبرهن | TPTP وCLIF وSMT-LIB وLADR من ترجمة واحدة، وتسمّي الأداة وتعدّ ما لا تستطيع تصديره |
| استخدامه من مساعد ذكاء اصطناعي | خادم MCP، فيستطيع Claude أو Cursor قيادة كل ذلك من محادثة |

## شغّل المدقق بنفسك

الملفات الثلاثة موجودة في المستودع. المخرجات أدناه مقتطعة إلى الحقول
المهمة.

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

التشغيل الثالث يجري الاستنتاج نفسه كالأول. لقد كتبت إحدى القواعد،
لذلك لا تستطيع الشهادة حمل تلك القاعدة إلا كافتراض، لا كحقيقة. لهذا
يتغير الحكم، ويفشل اختبار إن توقف عن التغير أبدًا.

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

## شغّله على أنطولوجياك

ملفات الاختبار تلك تأتي مع المستودع. الآن جرّب الشيء نفسه على ملف
تكتبه بنفسك. يستغرق الأمر نحو دقيقة.

</div>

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

<div dir="rtl">

تدخل ثلاث ثلاثيات وتخرج ثلاث: الكوب قهوة، والكوب مشروب،
والإسبريسو صنف فرعي من المشروب. أي محرك استدلال RDFS يستطيع فعل
ذلك. المختلف هو الدليل الذي يتركه التشغيل خلفه.

</div>

```bash
lake exe oo-cert /tmp/oo-demo/cert/asserted.tsv /tmp/oo-demo/cert/derivations.tsv
{"ok":true,"asserted":3,"derivations":3,"theorem":"OOCert.certificate_sound"}
```

<div dir="rtl">

الآن اكذب على المدقق. احتفظ بالمقدمات وزوّر نتيجة واحدة، بحيث
تقول إن الكوب بيرة:

</div>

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

<div dir="rtl">

يخرج المدقق برمز 1 ويعطي رقم السطر السيئ. ويسمّي القاعدة أيضًا
ويعرض المقدمات، لترى بنفسك أنها لا تدعم النتيجة.

### ما يحتويه البرهان

البرهان ملفان مفصولان بعلامات جدولة، 1.3 KB إجمالًا للتشغيل أعلاه.
الأول، `asserted.tsv`، يحتوي ادعاءاتك:

</div>

```
<ex:myCup>      <rdf:type>          <ex:Espresso>
<ex:Coffee>     <rdfs:subClassOf>   <ex:Drink>
<ex:Espresso>   <rdfs:subClassOf>   <ex:Coffee>
```

<div dir="rtl">

الملف الثاني، `derivations.tsv`، يحتوي سطرًا لكل خطوة: القاعدة، ثم
النتيجة، ثم المقدمات التي جاءت منها.

</div>

```
rdfs9    <ex:myCup> <rdf:type> <ex:Coffee>              <ex:myCup> <rdf:type> <ex:Espresso>        <ex:Espresso> <rdfs:subClassOf> <ex:Coffee>
rdfs11   <ex:Espresso> <rdfs:subClassOf> <ex:Drink>     <ex:Espresso> <rdfs:subClassOf> <ex:Coffee> <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
rdfs9    <ex:myCup> <rdf:type> <ex:Drink>               <ex:myCup> <rdf:type> <ex:Coffee>          <ex:Coffee> <rdfs:subClassOf> <ex:Drink>
```

<div dir="rtl">

هذا هو البرهان كله. تستطيع التحقق منه دون اتصال، ولا نموذج ولا
مورّد مشارك.

يقرأ هذا المدقق كل سطر ويشتق النتيجة مجددًا من مقدمات ذلك السطر،
وفق القاعدة التي يسمّيها السطر. ويتحقق من أن كل مقدمة إما مؤكَّدة
أو مستنتَجة بسطر **أسبق**. أي شخص يستطيع كتابة مدقق كهذا. هذا
المدقق لديه نظرية سلامة.

### من يفحص الشهادة، ومتى

الشهادة ملف. من يملكها يستطيع فحصها متى شاء.

| من | متى | ما يشغّله |
| --- | --- | --- |
| أنت، في الحلقة | عند كل تشغيل، قبل أن تثق بإجابة | `lake exe oo-cert`، بجانب محرك الاستدلال |
| مراجع | عندما يصل تغيير | الأمر نفسه في CI، على الأثر الذي أنتجه التشغيل |
| مدقق، بعد أشهر | بعد زمن طويل من انتقال المحرك | الأمر نفسه، على الملفات المؤرشفة |
| وكيل آخر | عندما يحصل على ادعاء من وكيل لا يثق به | الأمر نفسه، قبل أن يتصرف بناءً على الادعاء |

هذه الأداة لا تبث شيئًا ولا تتصل بالمنزل أبدًا. المحرك والمدقق
يلتقيان فقط عبر ملفات على القرص، ولا بروتوكول بينهما. هذا ما يجعل
السطرين الأخيرين ممكنين. مدقق يفحص ادعاءً العام المقبل يحتاج
الملفين وبناء Lean، لا نسخة عاملة من هذا البرنامج.

تسجل الشهادة أيضًا بصمة للتأكيدات التي استخدمها التشغيل، في
`asserted.sha256` بجانب الملفين الآخرين. أي شخص لديه المخزن يستطيع
تشغيل `certificate-check <dir>`. يقرأ البصمة من الملف، ويحسب
البصمة نفسها من المخزن، ويبلغ إن اتفقتا.

الإجابة محدودة، والأمر يقول ذلك. البصمة تربط شهادة ببايتات، لا
بحالة عالم. مخزن يتغير ثم يعود كما كان يعطي الإجابة نفسها. النسخة
على مستوى الأنواع من هذا هي [القرار
0010](docs/decisions/0010-the-input-is-a-value-and-not-a-store.md)،
وذلك العمل ما زال مفتوحًا.

حالة واحدة تستحق الشرح لأنك ستصادفها. افتراضيًا يكتب أمر `reason`
استنتاجاته في المخزن، لذا فحص بعد تشغيل كهذا سيجد ثلاثيات أكثر مما
تسرده الشهادة. سيعطي التقرير ذلك كسبب، ولا يقول *رسم مختلف* إلا
عندما يحمل المخزن ثلاثية لم يستنتجها التشغيل.

افتراضيان قد يوقعانك. التخزين في الذاكرة ما لم تضبط
`OPEN_ONTOLOGIES_STORAGE_MODE=persistent`. تسلسل `load` ثم
`reason` يبدأ من مخزن فارغ ولا يعتمد شيئًا. الأداة تحذّرك، لكن
التحذير سهل الفوات.

`--data-dir` راية لا متغير بيئة، لذا تشغيل تجريبي دونها يكتب في
`~/.open-ontologies`، بجانب عملك الحقيقي تمامًا.

القواعد خلف كل هذا ليست سهلة الاتباع، لكن الجهد يستحق.
[docs/decisions](docs/decisions/) تسرد كل قاعدة وما أمسكته.

## ثلاثة ادعاءات كانت تؤخذ على الثقة

![Three claims, each checked against a real run of the engine](docs/assets/certified-claims.svg)

يذكر الربط المتقاطع نوع مطابقة، ولم يكن شيء يتحقق منه. الآن يستدل
المحرك على كل جانب على حدة، ويقارن ما يستلزمه كل جانب عبر الربط،
ويبلغ أضيق نوع مطابقة تدعمه الأدلة.

عندما لا تدعم الاستلزامات `exactMatch`، يخفّض التقرير درجتها ويقدم
سببًا. ويسرد التقرير أيضًا كل مصطلح يتركه الربط المتقاطع. المخرجات
SSSOM صالحة، فتستطيع أدواتك الحالية قراءتها.

الفحص مقارنة لموضع مصطلحين في هرميتيهما. لا يفهم ما يعنيه
المصطلحان، فقط أين يقعان، لذا مصطلحان شقيقان تحت الأب المربوط نفسه
سيبدوان متطابقين له. لهذا يستطيع دحض نوع مطابقة لكن لا يستطيع أبدًا
جعله أقوى. الأب المفقود يُسمّى كفجوة. السطر بلا شيء للمقارنة لا
يُعتمد.

هناك أيضًا اختبار أشد من التخفيض. يحمل المحرك الادعاءات المترجمة
إلى الأنطولوجيا الهدف ويستدل مجددًا. إن أنتج ذلك تصادمًا، فالهدف
يناقض شيئًا جلبه الربط، وعلى شخص حلّه. الأمر يسمى `crosswalk-probe`.

قد تختلف السياقات. الطيور تطير، والبطاريق طيور، والبطاريق لا تطير،
لذا رسم واحد يحمل الثلاثة غير متسق، وهذا المحرك يجد التصادم. بدلًا
من ذلك يستدل كل وحدة بنفسها، والحقيقة تُعد صحيحة في كل مكان عندما
تستلزمها k من n وحدة.

النتائج العددية قد تحمل شهادة أيضًا. يعيد `oo-matcert` حساب ضرب
المصفوفات من التعريف ويطبع `MatCert.mul_of_check` عندما يقبل. هذا
الضمان يصح للأعداد الصحيحة فقط.

فحص Freivalds أرخص لكنه يعطي احتمالًا فقط. يُبلَّغ كرأي مع حده
مطبوعًا. الفاصلة العائمة تبلغ تسامحًا، لأن برهانًا على الأعداد
الحقيقية لا يقول شيئًا عن IEEE-754.

</div>

```bash
open-ontologies batch plan.json   # crosswalk-certify, crosswalk-probe, modules --threshold k, matcert
open-ontologies crosswalk-probe source.ttl target.ttl mapping.tsv   # exits 1 on a clash
```

<div dir="rtl">

## ما تبرهنه الأداة

| تسأل | تحصل على | فُحص مقابل |
| --- | --- | --- |
| ما يستلزمه OWL هذا | شهادة اشتقاق | `OOCert.certificate_sound` |
| ما يتبع وفق قواعدي | شهادة يقول حكمها إنها تعتمد على قواعدك | `OOCert.horn_certificate_sound` |
| هل هذا قابل للإشباع | نموذج منتهٍ | `Dl.satisfiable_of_checkModel` |
| هل نموذج الحلّال أصيل | النموذج، أعيد تشغيله | `Fol.satisfiable_of_check` |
| هل هذا غير متسق | دحض | `OOCert.refutation_sound` |
| هل تناسب هذه البيانات الأشكال | تقرير تحقق | `Shacl.validate_spec` |
| هل ما زالت شريحة استرجاع تدعم الإجابة | نتيجة حفاظ لكل ادعاء | `OOCert.certificate_sound` |

شريحة استرجاع بتغطية 99% قد تفقد الثلاثية الوحيدة التي تحتاجها
إجابة. شريحة بتغطية 60% قد تحتفظ بكل ادعاء مهم. التغطية مجرد
وكيل، وترتفع كلما كبرت الشريحة.

لذا، مسترجع مضبوط على التغطية يتعلم جلب ثلاثيات أكثر، وهذا ليس
الشيء نفسه كجلب الصحيحة. الحفاظ على الاستلزام هو الخاصية التي
تريدها، ولهذه الشرائح تستطيع الأداة تقريرها وتعطي شهادة واحدة لكل
ادعاء. [القرار
0007](docs/decisions/0007-a-slice-preserves-a-conclusion-or-it-does-not.md)
يشرح لماذا.

قياس الفقد هو ثاني أفضل إجابة. أفضل إجابة مجموعة فرعية لا تستطيع
فقد أي شيء. يحسب `onto_module_extract` واحدة: وحدة محلية نحوية على
توقيع.

كل استلزام للأنطولوجيا الكاملة على تلك المصطلحات هو أيضًا استلزام
للمجموعة الفرعية.

ذلك الضمان نظرية لـ Cuenca Grau وHorrocks وKazakov وSattler (JAIR
31, 2008). هذه الأداة تستشهد به، وليس لدينا فحص آلي لهذا الضمان.
وأيضًا، لا ملف في [lean/](lean/) يتعامل مع المحلية، والتقرير يقول
ذلك.

لذا التقرير لا يشير إلى نظرية بُرهنت في هذا المشروع. بدلًا من ذلك
يستدل على الأنطولوجيا والوحدة ثم يسرد كل النتائج على التوقيع التي
تفوتها الوحدة. على أنطولوجيا البيتزا في هذا المستودع، الوحدة 238 من
1,345 بديهية.

وجد ذلك التشغيل 2,583 اختلافًا، ولم يكن أي منها نتيجة مفقودة.
يطبق `onto_conservative_check` الآلية نفسها على دورة حياة
الأنطولوجيا ويجيب عن سؤال واحد: هل إضافة هذه البديهيات تغيّر أي
عاقبة على الأسماء التي استخدمتها الأنطولوجيا أصلًا؟ [القرار
0011](docs/decisions/0011-a-module-carries-a-theorem-and-a-slice-carries-a-measurement.md)
فيه التفاصيل.

## التثبيت

</div>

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

<div dir="rtl">

لـ macOS بمعالج Intel وWindows الأصلي وأنظمة أخرى، انظر
[docs/quickstart.md](docs/quickstart.md) و[docs/windows.md](docs/windows.md).

صورة Docker لـ linux/amd64 فقط. إن كنت على Mac بسيليكون Apple،
ستحتاج تشغيلها تحت محاكاة:
`docker run --rm -i --platform linux/amd64 ghcr.io/fabio-rovai/open-ontologies:latest`.

أمر `serve` يبدأ خادم MCP يتحدث JSON-RPC عبر stdin وstdout. بمجرد
بدئه، يبدو وكأنه علّق لأنه ينتظر عميلًا. هذا متوقع. من طرفية،
استخدم الأوامر الفرعية CLI، مثلًا `open-ontologies validate <file.ttl>`.

## الاتصال بـ Claude

لـ Claude Code، شغّل هذا من دليل مشروعك.

</div>

```bash
claude mcp add --transport stdio open-ontologies -- open-ontologies serve
```

<div dir="rtl">

لـ Claude Desktop على macOS، أضف هذه الكتلة إلى
`~/Library/Application Support/Claude/claude_desktop_config.json`.

</div>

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

<div dir="rtl">

أعد تشغيل Claude Desktop لتحميل أدوات `onto_*`. لـ Cursor وWindsurf
وZed وVS Code، انظر [docs/quickstart.md](docs/quickstart.md).

## النجوم

<a href="https://star-history.com/#fabio-rovai/open-ontologies&Date">
  <img src="https://api.star-history.com/svg?repos=fabio-rovai/open-ontologies&type=Date" alt="Star history" width="600">
</a>

</div>
