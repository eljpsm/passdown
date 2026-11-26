A definition after the only paragraph of the only item[^a]:

- a

  [^a]: Last block.

A definition before it[^b]:

- [^b]: First block.

  b

Ordered, in a quote[^c]:

> 3. c
>
>    [^c]: In a quote.

A task item[^d]:

- [ ] d

  [^d]: Task.

A blank below a lone checkbox already keeps the list loose[^q]:

- [ ]

  q

  [^q]: Below a checkbox.

Two definitions[^e][^f]:

- e

  [^e]: One.

  [^f]: Two.

An unused definition is removed:

- g

  [^unused]: Nobody points here.

Nested, inside a tight item[^h]:

- outer
  - h

    [^h]: Nested.
- next

Inside a definition that moves too[^i][^j]:

- i

  [^i]: Outer.

      - j

        [^j]: Inner.

More than one item keeps the blank between items[^k]:

- k

  [^k]: Many items.
- l

Two blocks left keep the blank between them[^m]:

- m

  [^m]: Middle.

  n

A code block alone renders the same either way[^o]:

- ```sh
  o
  ```

  [^o]: After code.

A comment already there stays:

- p

  <!-- -->
