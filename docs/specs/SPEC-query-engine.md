# Spec: query-engine

## Objective

ทำให้ search, filter, formula, computed property, sort, group, limit และ aggregate เป็น Query pipeline เดียวที่ทำงานกับ Dataset เดียวกัน และคืนผลลัพธ์ที่ทุก View ใช้ร่วมกันได้

## Query definition

```yaml
query:
  search:
    text: กาแฟ
    mode: hybrid
    fields: [file.name, body, tags]
  filter: 'status != "archived"'
  computed:
    tag_count: 'len(file.tags)'
  sort:
    - property: priority
      direction: desc
    - property: file.name
      direction: asc
  group_by:
    - property: status
      direction: asc
  limit: 30
```

`search` เป็น optional scoring predicate; `filter` เป็น boolean predicate; `computed` เพิ่ม property ชั่วคราวใน query scope; sort/group/limit ทำบน typed property value; aggregate ใช้กับ group/widget

## Execution pipeline

```text
Dataset
 → source selection
 → property resolution
 → search scoring (optional)
 → filter
 → computed/formula properties
 → sort
 → group
 → limit/offset
 → aggregate
 → Projection
```

สูตรที่ filter ต้องใช้ได้ต้องผ่าน property resolver เดียวกับ formula column. Query engine ไม่รับ GPUI type และไม่ทำ layout

## Search compatibility

รักษา modes จาก ZIP:

- `text`: case-insensitive substring
- `keyword`: Thai-aware tokenizer + BM25 (`k1=1.2`, `b=0.75`)
- `vector`: deterministic hashed n-gram cosine, dimension 512
- `hybrid`: `0.5 * BM25_normalized + 0.5 * cosine`
- `similar`: similarity กับ document key ที่ระบุ

Search index เป็น cache/rebuildable และ search result เป็น Query Projection ไม่ใช่ Document model ชุดใหม่

## Formula ownership

Formula parsing/evaluation ต้องเรียก `bl1z` หรือ `bl1z_base::formula` ผ่าน seam เดียวเมื่อ parity fixtures ตรงกัน. ห้ามคัดลอก lexer/parser/evaluator จาก ZIP มาเป็น implementation ชุดที่สอง

Compatibility fixtures ต้องครอบคลุม `if`, `not`, `contains`, `hasTag`, `len`, `lower`, `upper`, `number`, `text`, `empty`, boolean groups, comparison, arithmetic และ null/missing behavior

## Query result

```text
QueryResult {
  rows: Vec<Row>,
  groups: Vec<Group>,
  aggregates: Vec<AggregateValue>,
  total_before_limit: usize,
  diagnostics: Vec<QueryDiagnostic>,
}

Row {
  document_path: RelativePath,
  fields: Map<PropertyName, ResolvedProperty>,
  score: optional f32,
}
```

ผลลัพธ์ต้อง deterministic: score เท่ากันเรียงด้วย document path; group key ต้อง stable; diagnostics ต้องบอก expression/property ที่ผิดโดยไม่ทำให้ทั้ง view พัง เว้นแต่ schema mode ขอ strict error

## Rust-level interface target

```text
QueryEngine::execute(dataset, query, options) -> Result<QueryResult, QueryError>
PropertyResolver::resolve(document, property, context) -> ResolvedProperty
SearchIndex::build(dataset, fields, config) -> SearchIndex
SearchIndex::score(search_request) -> Vec<SearchHit>
```

ชื่อและชนิดจริงต้อง lock ด้วย contract tests ก่อน implementation; interface ห้ามมี GPUI/window/renderer

## Success criteria

- query เดียวกันนำไปใช้กับ table/list/kanban/dashboard widget ได้
- formula property ใช้ filter/sort/group/aggregate ได้
- search ไทย/อังกฤษและ modes เดิมให้ผลตาม regression fixtures
- query เปลี่ยนโดยไม่เขียน Document
- missing property, invalid formula และ corrupt document มี diagnostics ที่ deterministic
