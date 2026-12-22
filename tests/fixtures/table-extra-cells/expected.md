The parser drops the third cell, so padding this table would delete it:

| a | b |
|---|---|
| 1 | 2 | 3 |

A pipe in code, or an empty cell, is no extra cell:

| a        | b   |
| -------- | --- |
| `x \| y` | 2   |
|          | 3   |
| short    |     |
