---
spec: csv-export
lang: ja
---

# CSV出力方式の選択

## 型

- 件数 (rows): 1〜100000

## 出力方式

- **CSV-001** 出力方式は次の判定表に従わなければならない。
  - 照合: `cli "sh export.sh {rows}"`

判定表: 出力方式 (mode)

| 件数 | → | 方式 |
|---|---|---|
| 1〜999 | → | sync |
| 1000 | → | sync |
| 1001以上 | → | queue |
